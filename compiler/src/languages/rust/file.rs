//! The files that are written for a `.proto` file.

use crate::analyzer::pool::{DescriptorPool, EnumId, FileId, MessageId};
use crate::generator::{call, strip_proto, sub, Output, Printer, Request};
use crate::languages::rust::annotations::ALL_ANNOTATIONS;
use crate::languages::rust::context::{Context, FileContext};
use crate::languages::rust::entry_point::{self, c_hex_escape};
use crate::languages::rust::names::{def_init_name, descriptor_info_name, EnumValueNames};
use crate::languages::rust::options::Options;
use crate::languages::rust::{cpp_names, enums, extension, message, runtime_limits};
use std::collections::{HashMap, HashSet};

/// Version of the Rust runtime that belongs to this generator.
const RUNTIME_VERSION: &str = "0.37.1-release";

const DEPENDENCIES_WITHOUT_CODE: [&str; 2] = [
    "google/protobuf/cpp_features.proto",
    "google/protobuf/java_features.proto",
];

pub fn generate(
    request: &Request,
    options: &Options,
    crate_names: &HashMap<String, String>,
    file: FileId,
    output: &mut Output,
) -> Result<(), String> {
    let pool = request.pool;
    runtime_limits::check(pool, file)?;
    check_enum_value_names(pool, file)?;
    let file_context = FileContext::new(request, options, crate_names, file);
    let ctx = Context::new(&file_context);
    let base_name = strip_proto(&pool[file].name);

    let code = generate_rust(ctx);
    let code = ctx.annotations.resolve(&code, &pool[file].name);
    let extension = if ctx.is_upb() { "u" } else { "c" };
    output.add(format!("{base_name}.{extension}.pb.rs"), code);
    // The first file also gets the one that has all others as modules.
    if request.files.first() == Some(&file) {
        output.add(entry_point::path(ctx), entry_point::generate(ctx));
    }
    if ctx.is_cpp() {
        output.add(format!("{base_name}.pb.thunks.cc"), generate_thunks(ctx));
    }
    ctx.check_crate_names()
}

/// Values need a letter or digit for their name in Rust.
fn check_enum_value_names(pool: &DescriptorPool, file: FileId) -> Result<(), String> {
    for id in enums_in_file(pool, file) {
        let names = EnumValueNames::new(&pool[id].name);
        for value in &pool[id].values {
            let value = &pool[*value];
            if names.get(&value.name).is_empty() {
                return Err(format!(
                    "Enum value {} has no letters for its name in Rust.",
                    value.full_name
                ));
            }
        }
    }
    Ok(())
}

fn add_nested(pool: &DescriptorPool, id: MessageId, messages: &mut Vec<MessageId>) {
    messages.push(id);
    for nested in &pool[id].nested {
        add_nested(pool, *nested, messages);
    }
}

/// All messages of a file, parents before children.
fn messages_in_file(pool: &DescriptorPool, file: FileId) -> Vec<MessageId> {
    let mut messages = Vec::new();
    for message in &pool[file].messages {
        add_nested(pool, *message, &mut messages);
    }
    messages
}

fn enums_in_file(pool: &DescriptorPool, file: FileId) -> Vec<EnumId> {
    let mut enums = pool[file].enums.clone();
    for message in messages_in_file(pool, file) {
        enums.extend(&pool[message].enums);
    }
    enums
}

/// Whether a file or anything it imports declares extensions. There is no
/// code for extensions yet, so such files cannot support reflection.
pub fn file_or_imports_have_extensions(pool: &DescriptorPool, file: FileId) -> bool {
    let mut visited = HashSet::new();
    let mut queue = vec![file];
    while let Some(file) = queue.pop() {
        if !visited.insert(file) {
            continue;
        }
        let mut messages = messages_in_file(pool, file).into_iter();
        if !pool[file].extensions.is_empty()
            || messages.any(|message| !pool[message].extensions.is_empty())
        {
            return true;
        }
        queue.extend(&pool[file].dependencies);
    }
    false
}

fn generate_rust(ctx: Context) -> String {
    let mut printer = Printer::new();
    let p = &mut printer;
    p.push_variables(vec![
        sub("std", "::std"),
        sub("pb", "::protobuf"),
        sub("pbi", "::protobuf::__internal"),
        sub("pbr", "::protobuf::__internal::runtime"),
        sub("Result", "::std::result::Result"),
        sub("Option", "::std::option::Option"),
    ]);
    p.emit(
        vec![sub("expected_runtime_version", RUNTIME_VERSION)],
        r#"
            const _: () = $pbi$::assert_compatible_gencode_version("$expected_runtime_version$");
        "#,
    );
    generate_public_imports(ctx, p);
    let file = &ctx.pool[ctx.file];
    for id in &file.messages {
        message::generate(ctx, p, *id);
        p.print_raw("\n");
    }
    for id in &file.enums {
        enums::generate(ctx, p, *id);
        p.print_raw("\n");
    }
    if ctx.options.annotate_code {
        p.print_raw(&format!(
            "// google.protobuf.GeneratedCodeInfo {ALL_ANNOTATIONS}\n"
        ));
    }
    for _ in &file.extensions {
        p.print_raw("\n");
    }
    if ctx.is_upb()
        && !ctx.options.strip_nonfunctional_codegen
        && !file_or_imports_have_extensions(ctx.pool, ctx.file)
    {
        generate_def_init(ctx, p);
    }
    printer.into_string()
}

/// Makes the types of publicly imported files from other crates available.
fn generate_public_imports(ctx: Context, p: &mut Printer) {
    let mut visited = HashSet::new();
    let mut queue = vec![ctx.file];
    while let Some(id) = queue.pop() {
        let file = &ctx.pool[id];
        if !ctx.is_in_current_crate(id) && visited.insert(id) {
            // Files without messages and enums need a crate too.
            ctx.require_crate(id);
            for message in &file.messages {
                p.emit(
                    vec![sub("pkg::Msg", ctx.message_path(*message))],
                    r"
                        #[allow(unused_imports)]
                        pub use $pkg::Msg$;
                        #[allow(unused_imports)]
                        pub use $pkg::Msg$View;
                        #[allow(unused_imports)]
                        pub use $pkg::Msg$Mut;
                    ",
                );
            }
            for id in &file.enums {
                p.emit(
                    vec![sub("pkg::Enum", ctx.enum_path(*id))],
                    r"
                        #[allow(unused_imports)]
                        pub use $pkg::Enum$;
                    ",
                );
            }
        }
        let imports = file.public_dependencies.iter();
        queue.extend(imports.map(|index| file.dependencies[*index as usize]));
    }
}

/// Writes the function that builds the descriptors of the file, which
/// reflection needs.
fn generate_def_init(ctx: Context, p: &mut Printer) {
    let pool = ctx.pool;
    let file = &pool[ctx.file];
    let mut enums = enums_in_file(pool, ctx.file);
    enums.retain(|id| pool[*id].is_closed());
    enums.sort_by(|a, b| pool[*a].full_name.cmp(&pool[*b].full_name));
    p.emit(
        vec![
            sub("def_init", def_init_name(file)),
            sub("file_name", c_hex_escape(file.name.as_bytes())),
            sub(
                "descriptor_info",
                format!(
                    "{}__unstable::{}",
                    ctx.root_path(),
                    descriptor_info_name(file)
                ),
            ),
            call("deps", |p| {
                for dependency in &file.dependencies {
                    let module = ctx.module_of_file(*dependency);
                    let function = def_init_name(&pool[*dependency]);
                    p.emit(
                        vec![sub("mod", module), sub("dep_def_init", function)],
                        "$mod$$dep_def_init$($pbi$::Private),\n",
                    );
                }
            }),
            call("msgs", |p| {
                for message in messages_in_file(pool, ctx.file) {
                    p.emit(
                        vec![sub("type", ctx.message_path(message))],
                        "<$type$ as $pbr$::AssociatedMiniTable>::mini_table(),\n",
                    );
                }
            }),
            call("enums", |p| {
                for id in &enums {
                    p.emit(
                        vec![sub("type", ctx.enum_path(*id))],
                        "<$type$ as $pbr$::AssociatedMiniTableEnum>::mini_table(),\n",
                    );
                }
            }),
            sub("exts", ""),
        ],
        r#"
            #[doc(hidden)]
            pub fn $def_init$(_private: $pbi$::Private) -> $pbr$::DefPoolInit {
              static INIT: $std$::sync::OnceLock<$pbr$::DefPoolInit> =
                  $std$::sync::OnceLock::new();
              *INIT.get_or_init(|| {
                // SAFETY: This is the file's own name and descriptor, the inits of
                // the files it imports, and its own MiniTables in upb's layout order.
                unsafe {
                  $pbr$::build_def_init(
                    c"$file_name$",
                    $descriptor_info$.descriptor,
                    &[
                      $deps$
                    ],
                    &[
                      $msgs$
                    ],
                    &[
                      $enums$
                    ],
                    &[
                      $exts$
                    ],
                  )
                }
              })
            }
        "#,
    );
}

/// Writes the C++ functions that the Rust code calls.
fn generate_thunks(ctx: Context) -> String {
    let pool = ctx.pool;
    let file = &pool[ctx.file];
    let mut printer = Printer::new();
    let p = &mut printer;
    p.emit(
        vec![
            sub("proto_h", cpp_names::header_file(pool, ctx.file)),
            call("proto_deps_h", |p| {
                for dependency in &file.dependencies {
                    if ctx.options.strip_nonfunctional_codegen
                        && DEPENDENCIES_WITHOUT_CODE.contains(&pool[*dependency].name.as_str())
                    {
                        continue;
                    }
                    p.emit(
                        vec![sub(
                            "proto_dep_h",
                            cpp_names::header_file(pool, *dependency),
                        )],
                        r#"
#include "$proto_dep_h$"
                  "#,
                    );
                }
            }),
        ],
        r#"
#include "$proto_h$"
          $proto_deps_h$
#include "google/protobuf/map.h"
#include "google/protobuf/repeated_field.h"
#include "google/protobuf/repeated_ptr_field.h"
#include "rust/cpp_kernel/serialized_data.h"
#include "rust/cpp_kernel/strings.h"
          // Must be included last.
#include "google/protobuf/port_def.inc"

              PROTOBUF_IGNORE_DEPRECATION_START
        "#,
    );
    for id in &file.messages {
        p.emit(
            vec![sub("Msg", &pool[*id].full_name)],
            r"
                // $Msg$
            ",
        );
        message::generate_thunks(ctx, p, *id);
        p.print_raw("\n");
    }
    for id in &file.enums {
        p.emit(
            vec![sub("enum", &pool[*id].full_name)],
            r"
                // $enum$
            ",
        );
        p.print_raw("\n");
    }
    for id in &file.extensions {
        extension::generate_thunks(ctx, p, *id);
    }
    p.emit(
        vec![],
        r#"
      PROTOBUF_IGNORE_DEPRECATION_STOP

#include "google/protobuf/port_undef.inc"
    "#,
    );
    printer.into_string()
}
