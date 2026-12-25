//! Compares the generated code with that of the official compiler.
//!
//! The files in `expected` come from protoc 37.1. To recreate them, run this
//! in `tests` for each test, with its directory, parameter and files:
//!
//! ```text
//! protoc -Iprotos --php_out=PARAMETER:expected/DIRECTORY FILE...
//! ```
//!
//! The C code needs `--unsafe_allow_out_dir_escape` and
//! `expected/c_types/out` as the directory, `names.proto` needs
//! `--experimental_editions`, and the internal classes need `-Iinternal`.

use protoc_rs::analyzer::{compile, BuildConfig, CombinedResolver, FileResolver};
use protoc_rs::generator::Request;
use protoc_rs::languages::php::generate;
use protoc_rs::schema::plugin::GeneratedFile;
use std::path::{Path, PathBuf};

fn tests_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/languages/php")
}

/// The files in a directory of the tests.
struct Directory(&'static str);

const PROTOS: Directory = Directory("protos");

impl FileResolver for Directory {
    fn resolve(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(tests_directory().join(self.0).join(name)).ok()
    }
}

/// One file with that name and text.
struct Source(&'static str, &'static str);

impl FileResolver for Source {
    fn resolve(&self, name: &str) -> Option<String> {
        (name == self.0).then(|| self.1.to_string())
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
fn error_of(source: &'static str, parameter: &str) -> String {
    run(&Source("a.proto", source), &["a.proto"], parameter).unwrap_err()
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
        let content = file.content.as_deref().unwrap();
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
    let files = ["shop/base.proto", "shop/catalog.proto", "plain.proto"];

    // Act
    let generated = run(&PROTOS, &files, "").unwrap();

    // Assert
    assert_expected(&generated, "default");
}

#[test]
fn names_for_json_are_passed_to_the_runtime() {
    // Arrange
    let files = ["shop/names.proto"];

    // Act
    let generated = run(&PROTOS, &files, "").unwrap();

    // Assert
    assert_expected(&generated, "names");
}

#[test]
fn metadata_of_some_packages_is_aggregated() {
    // Arrange
    let parameter = "aggregate_metadata=other#shop";

    // Act
    let generated = run(&PROTOS, &["shop/base.proto"], parameter).unwrap();

    // Assert
    assert_expected(&generated, "aggregated");
}

#[test]
fn c_code_has_the_classes_and_descriptors() {
    // Arrange
    let files = [
        "google/protobuf/any.proto",
        "google/protobuf/timestamp.proto",
    ];

    // Act
    let mut generated = run(&PROTOS, &files, "internal_generate_c_wkt").unwrap();

    // Assert
    generated.truncate(1);
    assert_eq!(
        generated[0].name.take().as_deref(),
        Some("../ext/google/protobuf/wkt.inc")
    );
    generated[0].name = Some("wkt.inc".to_string());
    assert_expected(&generated, "c_types/ext/google/protobuf");
}

#[test]
fn internal_classes_are_only_for_the_descriptor_file() {
    // Arrange
    let source = "syntax = \"proto3\";";

    // Act
    let error = error_of(source, "internal");

    // Assert
    let expected = "Can only generate PHP code for google/protobuf/descriptor.proto.\n";
    assert_eq!(error, expected);
}

#[test]
fn internal_classes_may_have_closed_enums() {
    // Arrange
    let file = "google/protobuf/descriptor.proto";
    let descriptor = Directory("internal");

    // Act
    let generated = run(&descriptor, &[file], "internal").unwrap();

    // Assert
    assert_expected(&generated, "internal");
}

#[test]
fn unknown_options_are_errors() {
    // Arrange
    let source = "syntax = \"proto3\";";

    // Act
    let error = error_of(source, "unknown=1");

    // Assert
    assert_eq!(error, "Unknown codegen option: unknown");
}

#[test]
fn aggregation_needs_packages() {
    // Arrange
    let source = "syntax = \"proto3\";";

    // Act
    let error = error_of(source, "aggregate_metadata=");

    // Assert
    assert_eq!(error, "Codegen option needs a value: aggregate_metadata");
}

#[test]
fn closed_enums_are_errors() {
    // Arrange
    let source = "syntax = \"proto2\"; enum E { A = 0; }";

    // Act
    let error = error_of(source, "");

    // Assert
    let expected = "Can't generate PHP code for closed enum E.  Please use either proto3 or \
                    editions without `enum_type = CLOSED`.\n";
    assert_eq!(error, expected);
}

#[test]
fn required_fields_are_errors() {
    // Arrange
    let source = "syntax = \"proto2\"; message M { required int32 a = 1; }";

    // Act
    let error = error_of(source, "");

    // Assert
    assert_eq!(error, "Can't generate PHP code for required field M.a.\n");
}

#[test]
fn groups_are_errors() {
    // Arrange
    let source = "syntax = \"proto2\"; message M { optional group G = 1 {} }";

    // Act
    let error = error_of(source, "");

    // Assert
    let expected = "Can't generate PHP code for group field M.g.  Use regular message encoding \
                    instead.\n";
    assert_eq!(error, expected);
}

#[test]
fn namespace_cannot_contain_code() {
    // Arrange
    let source = "syntax = \"proto3\"; option php_namespace = \"A;B\";";

    // Act
    let error = error_of(source, "");

    // Assert
    let expected = "Invalid character in PHP option php_namespace: character ';' is not allowed \
                    because it could enable code injection.";
    assert_eq!(error, expected);
}

#[test]
fn wrapper_type_without_a_value_is_an_error() {
    // Arrange
    let file = "google/protobuf/wrappers.proto";
    let source = Source(
        file,
        "syntax = \"proto3\"; message A { B b = 1; } message B {}",
    );

    // Act
    let result = run(&source, &[file], "");

    // Assert
    let expected = "The type of field A.b has no field called value.\n";
    assert_eq!(result.unwrap_err(), expected);
}
