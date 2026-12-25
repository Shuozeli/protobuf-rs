//! Compares the generated code with that of the official compiler.
//!
//! The files in `expected` come from protoc 37.1. To recreate them, run this
//! in `tests` for each test, with its directory, parameter and files:
//!
//! ```text
//! protoc -Iprotos --csharp_out=PARAMETER:expected/DIRECTORY FILE...
//! ```
//!
//! `nullable.proto` needs `--experimental_editions`.

use protoc_rs::analyzer::{compile, BuildConfig, CombinedResolver, FileResolver};
use protoc_rs::generator::Request;
use protoc_rs::languages::csharp::generate;
use protoc_rs::schema::plugin::GeneratedFile;
use std::path::{Path, PathBuf};

fn tests_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/languages/csharp")
}

/// The files in `protos`.
struct TestFiles;

impl FileResolver for TestFiles {
    fn resolve(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(tests_directory().join("protos").join(name)).ok()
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
    let files = ["shop/order.proto", "shop/plain.proto"];

    // Act
    let generated = run(&TestFiles, &files, "").unwrap();

    // Assert
    assert_expected(&generated, "default");
}

#[test]
fn nullable_reference_types() {
    // Arrange
    let files = ["shop/nullable.proto"];

    // Act
    let generated = run(&TestFiles, &files, "").unwrap();

    // Assert
    assert_expected(&generated, "nullable");
}

#[test]
fn internal_classes_in_directories_of_namespaces() {
    // Arrange
    let parameter = "internal_access,serializable,base_namespace=Example,file_extension=.g.cs";

    // Act
    let generated = run(&TestFiles, &["shop/order.proto"], parameter).unwrap();

    // Assert
    assert_expected(&generated, "internal");
}

#[test]
fn code_without_parts_that_do_nothing() {
    // Arrange
    let parameter = "experimental_strip_nonfunctional_codegen";

    // Act
    let generated = run(&TestFiles, &["shop/plain.proto"], parameter).unwrap();

    // Assert
    assert_expected(&generated, "stripped");
}

#[test]
fn unknown_options_are_errors() {
    // Arrange
    let source = "syntax = \"proto3\";";

    // Act
    let error = error_of(source, "serializable,unknown=1");

    // Assert
    assert_eq!(error, "a.proto: Unknown generator option: unknown");
}

#[test]
fn namespace_has_to_start_with_the_base_namespace() {
    // Arrange
    let source = "syntax = \"proto3\"; package foo.bar;";

    // Act
    let error = error_of(source, "base_namespace=Example");

    // Assert
    let expected = "a.proto: Namespace Foo.Bar is not a prefix namespace of base namespace Example";
    assert_eq!(error, expected);
}

#[test]
fn namespace_cannot_contain_code() {
    // Arrange
    let source = "syntax = \"proto3\"; option csharp_namespace = \"A {}\";";

    // Act
    let error = error_of(source, "");

    // Assert
    assert!(error.contains("csharp_namespace"), "{error}");
}

#[test]
fn wrapper_type_without_fields_is_an_error() {
    // Arrange
    let source = Source(
        "google/protobuf/wrappers.proto",
        "syntax = \"proto3\"; message A { B b = 1; } message B {}",
    );

    // Act
    let result = run(&source, &["google/protobuf/wrappers.proto"], "");

    // Assert
    let expected = "google/protobuf/wrappers.proto: A.b: the wrapper type has no fields.";
    assert_eq!(result.unwrap_err(), expected);
}
