//! The file that has the code of all `.proto` files as modules.

use crate::generator::{call, strip_proto, sub, Printer};
use crate::languages::rust::context::Context;
use crate::languages::rust::names::{
    descriptor_info_name, enum_name, extension_name, file_module_name, message_module_name,
    message_name,
};
use crate::schema::wire::DescriptorMessage;
use std::collections::HashSet;

/// Next to the first `.proto` file.
pub fn path(ctx: Context) -> String {
    let name = &ctx.pool[ctx.file].name;
    let directory = name.rfind('/').map_or("", |slash| &name[..=slash]);
    format!("{directory}{}", ctx.options.entry_point_file_name)
}

/// Path from the directory of a file to another file.
fn relative_path(from: &str, to: &str) -> String {
    let segments = |path: &str| -> Vec<String> {
        let segments = path.split('/');
        let segments = segments.filter(|segment| !segment.trim_ascii().is_empty());
        segments.map(str::to_string).collect()
    };
    let mut from_segments = segments(from);
    if !from.ends_with('/') {
        from_segments.pop();
    }
    let to_segments = segments(to);
    let pairs = from_segments.iter().zip(&to_segments);
    let shared = pairs.take_while(|(a, b)| a == b).count();
    let mut result = vec!["..".to_string(); from_segments.len() - shared];
    result.extend_from_slice(&to_segments[shared..]);
    result.join("/")
}

/// Whether two files have elements with the same name, so that they cannot
/// both be available without their modules.
fn has_collisions(ctx: Context) -> bool {
    let pool = ctx.pool;
    let mut types = HashSet::new();
    let mut values = HashSet::new();
    for file in ctx.crate_files.iter().map(|id| &pool[*id]) {
        for id in &file.messages {
            let message = &pool[*id];
            let name = message_name(pool, *id);
            let mut names = vec![format!("{name}View"), format!("{name}Mut"), name];
            let has_oneofs = message.oneofs.iter().any(|id| !pool.is_synthetic(*id));
            if !message.nested.is_empty()
                || !message.enums.is_empty()
                || !message.extensions.is_empty()
                || has_oneofs
            {
                names.push(message_module_name(&message.name));
            }
            if !names.into_iter().all(|name| types.insert(name)) {
                return true;
            }
        }
        for id in &file.enums {
            if !types.insert(enum_name(pool, *id)) {
                return true;
            }
        }
        for id in &file.extensions {
            if !values.insert(extension_name(&pool[*id])) {
                return true;
            }
        }
    }
    false
}

pub fn generate(ctx: Context) -> String {
    let mut printer = Printer::new();
    let p = &mut printer;
    let path = path(ctx);
    let has_collisions = has_collisions(ctx);
    for file in ctx.crate_files.iter().map(|id| &ctx.pool[*id]) {
        let extension = if ctx.is_upb() { "u" } else { "c" };
        let file_path = format!("{}.{extension}.pb.rs", strip_proto(&file.name));
        p.emit(
            vec![
                sub("file_path", relative_path(&path, &file_path)),
                sub("mod_name", file_module_name(file)),
            ],
            r#"
                #[path="$file_path$"]
                #[allow(nonstandard_style, unused)]
                pub mod $mod_name$;
            "#,
        );
        if !has_collisions {
            p.emit(
                vec![sub("mod_name", file_module_name(file))],
                r"
                    #[allow(nonstandard_style, unused)]
                    #[doc(inline)]
                    pub use $mod_name$::*;
                ",
            );
        }
    }
    if has_collisions {
        p.emit(
            vec![],
            r"
                // Crate-root re-exports (`pub use <mod>::*`) are disabled because
                // this crate contains symbol name collisions across file modules.
                // Use fully-qualified paths, e.g. `<crate>::<module>::YourType`.
            ",
        );
    }
    if ctx.is_upb() && !ctx.options.strip_nonfunctional_codegen {
        generate_descriptors(ctx, p);
    }
    printer.into_string()
}

fn generate_descriptors(ctx: Context, p: &mut Printer) {
    p.push_variables(vec![sub(
        "pbu",
        "::protobuf::__internal::runtime::__unstable",
    )]);
    p.emit(
        vec![],
        r"
            #[allow(nonstandard_style, unused)]
            pub mod __unstable {
        ",
    );
    for id in ctx.crate_files {
        let descriptor = ctx.pool.file_proto(*id).to_bytes();
        let file = &ctx.pool[*id];
        p.emit(
            vec![
                sub("name", descriptor_info_name(file)),
                sub("serialized_descriptor", c_hex_escape(&descriptor)),
                call("deps", |p| {
                    for dependency in &file.dependencies {
                        let module = match ctx.is_in_current_crate(*dependency) {
                            true => "super".to_string(),
                            false => ctx.crate_path(*dependency),
                        };
                        let name = descriptor_info_name(&ctx.pool[*dependency]);
                        p.emit(
                            vec![sub("mod", module), sub("dep_name", name)],
                            "&$mod$::__unstable::$dep_name$,\n",
                        );
                    }
                }),
            ],
            r#"
                pub static $name$: $pbu$::DescriptorInfo = $pbu$::DescriptorInfo {
                  descriptor: b"$serialized_descriptor$",
                  deps: &[
                    $deps$
                  ],
                };
            "#,
        );
    }
    p.emit(vec![], "}\n");
    p.pop_variables();
}

/// Escapes bytes for a string literal. Digits after a hexadecimal escape are
/// escaped too, so that they are not taken as a part of it.
pub fn c_hex_escape(bytes: &[u8]) -> String {
    let mut result = String::with_capacity(bytes.len());
    let mut follows_hex = false;
    for byte in bytes {
        let was_hex = std::mem::take(&mut follows_hex);
        match byte {
            b'\n' => result.push_str("\\n"),
            b'\r' => result.push_str("\\r"),
            b'\t' => result.push_str("\\t"),
            b'"' => result.push_str("\\\""),
            b'\'' => result.push_str("\\'"),
            b'\\' => result.push_str("\\\\"),
            b' '..=b'~' if !(was_hex && byte.is_ascii_hexdigit()) => result.push(char::from(*byte)),
            _ => {
                result.push_str(&format!("\\x{byte:02x}"));
                follows_hex = true;
            }
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn relative_paths_go_up_to_the_shared_directory() {
        // Arrange
        let targets = ["foo/a.rs", "foo/bar/a.rs", "baz/a.rs", "a.rs"];

        // Act
        let paths = targets.map(|target| relative_path("foo/generated.rs", target));

        // Assert
        assert_eq!(paths, ["a.rs", "bar/a.rs", "../baz/a.rs", "../a.rs"]);
    }

    #[test]
    fn hex_digits_after_a_hex_escape_are_escaped() {
        // Arrange
        let bytes = b"a\x01bg'\n\xff";

        // Act
        let escaped = c_hex_escape(bytes);

        // Assert
        assert_eq!(escaped, r"a\x01\x62g\'\n\xff");
    }
}
