//! The `#include` lines at the start of files.

use crate::analyzer::pool::{FieldId, FileId};
use crate::generator::{strip_proto, sub, Printer};

use crate::languages::cpp::context::Context;
use crate::languages::cpp::field_traits::RepeatedType;
use crate::languages::cpp::file::FileGenerator;

const FEATURE_FILES: &[&str] = &[
    "google/protobuf/cpp_features.proto",
    "google/protobuf/java_features.proto",
];

/// Includes a header of the runtime.
pub fn include(p: &mut Printer, path: &str) {
    write_include(p, path, "");
}

fn include_and_export(p: &mut Printer, path: &str) {
    write_include(p, path, "// IWYU pragma: export");
}

fn write_include(p: &mut Printer, path: &str, suffix: &str) {
    p.emit(
        vec![sub("path", path), sub("export_suffix", suffix)],
        r#"
        #include "google/protobuf/$path$"$  export_suffix$
        "#,
    );
}

impl Context<'_> {
    /// The imports whose code is used.
    pub fn used_dependencies(&self, file: FileId) -> Vec<FileId> {
        let is_used = |file: &FileId| {
            let name = self.pool[*file].name.as_str();
            !self.options.strip_nonfunctional_code || !FEATURE_FILES.contains(&name)
        };
        let dependencies = self.pool[file].dependencies.iter().copied();
        dependencies.filter(is_used).collect()
    }
}

pub fn write_library_includes(generator: &FileGenerator, p: &mut Printer) {
    let (context, file) = (generator.context, generator.file);
    let has_descriptors = generator.has_descriptor_methods();
    let has_messages = !generator.messages.is_empty();
    let has_field = |matches: &dyn Fn(FieldId) -> bool| context.any_field(file, matches);

    if context.uses_implicit_weak_fields(file) {
        include(p, "implicit_weak_message.h");
    }
    if context.options.use_micro_strings {
        include(p, "micro_string.h");
    }
    include(p, "runtime_version.h");
    p.emit(
        vec![],
        r#"
        #if PROTOBUF_VERSION != 7037001
        #error "Protobuf C++ gencode is built with an incompatible version of"
        #error "Protobuf C++ headers/runtime. See"
        #error "https://protobuf.dev/support/cross-version-runtime-guarantee/#cpp"
        #endif
        "#,
    );
    include(p, "io/coded_stream.h");
    include(p, "arena.h");
    include(p, "arenastring.h");
    let mut messages = generator.messages.iter();
    if messages.any(|message| context.has_simple_base_class(message.id())) {
        include(p, "generated_message_bases.h");
    }
    if context.has_generated_methods(file) {
        include(p, "generated_message_tctable_decl.h");
    }
    include(p, "generated_message_util.h");
    include(p, "metadata_lite.h");
    if has_descriptors {
        include(p, "generated_message_reflection.h");
    }
    if has_messages && has_descriptors {
        include(p, "message.h");
    }
    if has_messages {
        include(p, "message_lite.h");
    }
    include_and_export(p, "repeated_field.h");
    if has_field(&|id| {
        context.pool[id].is_repeated()
            && !context.pool.is_map(id)
            && context.repeated_type(id) == RepeatedType::Proxy
    }) {
        include_and_export(p, "repeated_field_proxy.h");
    }
    include_and_export(p, "extension_set.h");
    if has_field(&|id| context.is_cord(id)) {
        p.emit(
            vec![],
            r#"
            #include "absl/strings/cord.h"
            "#,
        );
    }
    if has_field(&|id| context.pool.is_map(id)) {
        include_and_export(p, "map.h");
        include_and_export(p, "map_type_handler.h");
        if has_descriptors {
            include(p, "map_entry.h");
            include(p, "map_field.h");
        } else {
            include(p, "map_field_lite.h");
        }
    }
    if !generator.enums.is_empty() {
        if has_descriptors {
            include(p, "generated_enum_reflection.h");
        } else {
            include(p, "generated_enum_util.h");
        }
    }
    if generator.has_generic_services() {
        include(p, "service.h");
    }
    if has_descriptors && has_messages {
        include(p, "unknown_field_set.h");
    }
}

/// Includes the headers of the imported files.
pub fn write_dependency_includes(generator: &FileGenerator, p: &mut Printer) {
    write_imports(generator, p, ".pb.h");
}

fn write_imports(generator: &FileGenerator, p: &mut Printer, extension: &str) {
    let context = generator.context;
    for dependency in context.used_dependencies(generator.file) {
        let name = strip_proto(&context.pool[dependency].name);
        p.emit(
            vec![sub("name", name), sub("extension", extension)],
            r#"
            #include "$name$$extension$"
            "#,
        );
    }
}

/// Writes the start of a source file.
pub fn write_source_includes(generator: &FileGenerator, p: &mut Printer) {
    let (context, file) = (generator.context, generator.file);
    let has_descriptors = generator.has_descriptor_methods();
    let has_proto_header = context.options.proto_header;
    generator.write_banner(p);
    let extension = if has_proto_header {
        ".proto.h"
    } else {
        ".pb.h"
    };
    let header = format!("{}{extension}", strip_proto(&context.pool[file].name));
    p.emit(
        vec![sub("header", header)],
        r#"
        #include "$header$"

        #include <algorithm>
        #include <type_traits>
        "#,
    );
    include(p, "io/coded_stream.h");
    include(p, "generated_message_tctable_impl.h");
    include(p, "internal_visibility.h");
    include(p, "extension_set.h");
    include(p, "generated_message_util.h");
    include(p, "private_access.h");
    include(p, "wire_format_lite.h");
    if !has_descriptors && !generator.messages.is_empty() {
        include(p, "io/zero_copy_stream_impl_lite.h");
    }
    if has_descriptors {
        include(p, "descriptor.h");
        include(p, "generated_message_reflection.h");
        include(p, "reflection_ops.h");
        include(p, "wire_format.h");
    }
    if has_proto_header {
        write_imports(generator, p, ".proto.h");
    }
    if context.any_field(file, |id| context.is_cord(id)) {
        p.emit(
            vec![],
            r#"
            #include "absl/strings/internal/string_constant.h"
            "#,
        );
    }
    p.emit(
        vec![],
        r#"
        // @@protoc_insertion_point(includes)

        // Must be included last.
        "#,
    );
    include(p, "port_def.inc");
}
