//! Compares the generated code with that of the official compiler.
//!
//! The files in `expected` come from protoc 37.1. To recreate them, run this
//! in `tests` for each test, with its directory, parameter and files:
//!
//! ```text
//! protoc -Iprotos --cpp_out=PARAMETER:expected/DIRECTORY FILE...
//! ```

use protoc_rs::analyzer::{compile, BuildConfig, CombinedResolver, FileResolver};
use protoc_rs::generator::Request;
use protoc_rs::languages::cpp::generate;
use protoc_rs::schema::plugin::GeneratedFile;
use protoc_rs::schema::{DescriptorMessage, GeneratedCodeInfo};
use std::path::{Path, PathBuf};

fn tests_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/languages/cpp")
}

/// The files in `protos`.
struct TestFiles;

impl FileResolver for TestFiles {
    fn resolve(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(tests_directory().join("protos").join(name)).ok()
    }
}

/// One file with that name and text.
struct Source(&'static str, String);

impl FileResolver for Source {
    fn resolve(&self, name: &str) -> Option<String> {
        (name == self.0).then(|| self.1.clone())
    }
}

fn run(
    resolver: &dyn FileResolver,
    files: &[&str],
    parameter: &str,
) -> Result<Vec<GeneratedFile>, String> {
    let resolver = CombinedResolver::new(resolver);
    let compiled = compile(files, &resolver, BuildConfig::default());
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics);
    let response = generate(&Request {
        pool: &compiled.pool,
        files: &compiled.files,
        parameter,
    })?;
    Ok(response.file)
}

/// The error for a file with that text.
fn error_of(source: &str, parameter: &str) -> String {
    let source = Source("a.proto", source.to_string());
    run(&source, &["a.proto"], parameter).unwrap_err()
}

/// The error for a field of an edition 2023 message `M`.
fn field_error(field: &str) -> String {
    let source = format!(
        "edition = \"2023\"; import \"google/protobuf/cpp_features.proto\"; \
         message M {{ {field} }} enum E {{ A = 0; }}"
    );
    error_of(&source, "")
}

fn count_files(directory: &Path) -> usize {
    let entries = std::fs::read_dir(directory).unwrap();
    let paths = entries.map(|entry| entry.unwrap().path());
    let counts = paths.map(|path| match path.is_dir() {
        true => count_files(&path),
        false => 1,
    });
    counts.sum()
}

/// Compares files with all files in a directory in `expected`.
fn assert_expected(files: &[GeneratedFile], directory: &str) {
    let directory = tests_directory().join("expected").join(directory);
    for file in files {
        let name = file.name.as_deref().unwrap();
        let expected = std::fs::read_to_string(directory.join(name)).unwrap();
        let content = file.content.as_deref().unwrap_or_default();
        let content = String::from_utf8(content.to_vec()).unwrap();
        for (i, (line, expected)) in content.lines().zip(expected.lines()).enumerate() {
            assert_eq!(line, expected, "{name}:{}", i + 1);
        }
        assert_eq!(content.len(), expected.len(), "{name}");
    }
    assert_eq!(files.len(), count_files(&directory));
}

#[test]
fn default_options() {
    // Arrange
    let files = ["shop/order.proto", "shop/item.proto"];

    // Act
    let generated = run(&TestFiles, &files, "").unwrap();

    // Assert
    assert_expected(&generated, "default");
}

#[test]
fn file_with_lite_runtime() {
    // Arrange
    let files = ["shop/lite.proto"];

    // Act
    let generated = run(&TestFiles, &files, "").unwrap();

    // Assert
    assert_expected(&generated, "lite");
}

#[test]
fn implicit_weak_fields_have_a_file_for_each_message_and_extension() {
    // Arrange
    let parameter = "lite_implicit_weak_fields=4";

    // Act
    let generated = run(&TestFiles, &["shop/lite.proto"], parameter).unwrap();

    // Assert
    assert_expected(&generated, "weak");
}

#[test]
fn accessors_with_annotations_and_listeners_in_an_extra_header() {
    // Arrange
    let parameter = "annotate_accessor,inject_field_listener_events,proto_h,\
                     dllexport_decl=SHOP_API";

    // Act
    let generated = run(&TestFiles, &["shop/small.proto"], parameter).unwrap();

    // Assert
    assert_expected(&generated, "annotated");
}

#[test]
fn little_code_without_parts_that_do_nothing() {
    // Arrange
    let parameter = "code_size,experimental_strip_nonfunctional_codegen";

    // Act
    let generated = run(&TestFiles, &["shop/small.proto"], parameter).unwrap();

    // Assert
    assert_expected(&generated, "code_size");
}

#[test]
fn unknown_options_are_errors() {
    // Arrange
    let parameter = "lite,unknown=1";

    // Act
    let error = error_of("syntax = \"proto3\";", parameter);

    // Assert
    assert_eq!(error, "Unknown generator option: unknown");
}

#[test]
fn metadata_at_the_end_of_the_header() {
    // Arrange
    let parameter = "annotate_headers,annotation_pragma_name=metadata,\
                     annotation_guard_name=SHOP_METADATA,experimental_inline_annotations";

    // Act
    let generated = run(&TestFiles, &["shop/small.proto"], parameter).unwrap();

    // Assert
    assert_expected(&generated, "metadata");
}

#[test]
fn metadata_in_a_file_next_to_the_header() {
    // Arrange
    let source = Source(
        "a.proto",
        "syntax = \"proto3\"; message Shop {}".to_string(),
    );

    // Act
    let generated = run(&source, &["a.proto"], "annotate_headers").unwrap();

    // Assert
    let content = |name: &str| {
        let mut files = generated.iter();
        let file = files.find(|file| file.name.as_deref() == Some(name));
        file.and_then(|file| file.content.as_deref()).unwrap()
    };
    let metadata = GeneratedCodeInfo::from_bytes(content("a.pb.h.meta")).unwrap();
    let header = content("a.pb.h");
    assert!(!metadata.annotation.is_empty());
    for annotation in metadata.annotation {
        let range = annotation.begin.unwrap() as usize..annotation.end.unwrap() as usize;
        assert_eq!(&header[range], b"Shop");
        assert_eq!(annotation.path, [4, 0]);
    }
}

#[test]
fn weak_fields_are_not_supported() {
    // Arrange
    let source = "syntax = \"proto2\"; message M { optional M m = 1 [weak = true]; }";

    // Act
    let error = error_of(source, "");

    // Assert
    assert_eq!(error, "a.proto: Weak fields such as M.m are not supported.");
}

#[test]
fn too_few_files_for_implicit_weak_fields() {
    // Arrange
    let source = "syntax = \"proto3\"; message A {} message B {}";

    // Act
    let error = error_of(source, "lite_implicit_weak_fields=1");

    // Assert
    assert_eq!(
        error,
        "a.proto: There must be at least as many numbered .cc files as messages and extensions."
    );
}

#[test]
fn closed_enums_need_presence() {
    // Arrange
    let field = "E e = 1 [features.field_presence = IMPLICIT, \
                 features.(pb.cpp).legacy_closed_enum = true];";

    // Act
    let error = field_error(field);

    // Assert
    assert_eq!(
        error,
        "a.proto: Field M.e has a closed enum type with implicit presence."
    );
}

#[test]
fn legacy_closed_enum_needs_an_enum() {
    // Arrange
    let field = "int32 a = 1 [features.(pb.cpp).legacy_closed_enum = true];";

    // Act
    let error = field_error(field);

    // Assert
    assert_eq!(
        error,
        "a.proto: Field M.a specifies the legacy_closed_enum feature but has non-enum type."
    );
}

#[test]
fn string_type_needs_a_string() {
    // Arrange
    let field = "int32 a = 1 [features.(pb.cpp).string_type = VIEW];";

    // Act
    let error = field_error(field);

    // Assert
    assert_eq!(
        error,
        "a.proto: Field M.a specifies string_type, but is not a string nor bytes field."
    );
}

#[test]
fn string_type_and_ctype_exclude_each_other() {
    // Arrange
    let field = "bytes a = 1 [ctype = CORD, features.(pb.cpp).string_type = CORD];";

    // Act
    let error = field_error(field);

    // Assert
    assert_eq!(
        error,
        "a.proto: Field M.a specifies both string_type and ctype which is not supported."
    );
}

#[test]
fn extensions_cannot_be_cords() {
    // Arrange
    let field = "extensions 1; extend M { bytes a = 1 [features.(pb.cpp).string_type = CORD]; }";

    // Act
    let error = field_error(field);

    // Assert
    assert_eq!(
        error,
        "a.proto: Extension M.a specifies CORD string type which is not supported for extensions."
    );
}
