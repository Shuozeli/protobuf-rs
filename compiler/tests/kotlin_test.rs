//! Compares the generated code with that of the official compiler.
//!
//! The files in `expected` come from protoc 37.1. To recreate them, run this
//! in this directory (`tests/languages/kotlin`) for each test, with its parameter, directory and files:
//!
//! ```text
//! protoc -I../java/protos --kotlin_out=PARAMETER:expected/DIRECTORY FILE...
//! ```

use protoc_rs::analyzer::{compile, BuildConfig, CombinedResolver, FileResolver};
use protoc_rs::generator::Request;
use protoc_rs::languages::kotlin::generate;
use protoc_rs::schema::plugin::GeneratedFile;
use std::path::{Path, PathBuf};

fn tests_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/languages/kotlin")
}

/// The files in the directory `protos`.
struct Protos;

impl FileResolver for Protos {
    fn resolve(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(tests_directory().join("../java/protos").join(name)).ok()
    }
}

/// The file `a.proto` with that text.
struct Source(&'static str);

impl FileResolver for Source {
    fn resolve(&self, name: &str) -> Option<String> {
        (name == "a.proto").then(|| self.0.to_string())
    }
}

fn run(
    resolver: &dyn FileResolver,
    files: &[&str],
    parameter: &str,
) -> Result<Vec<GeneratedFile>, String> {
    let resolver = CombinedResolver::new(resolver);
    let compiled = compile(files, &resolver, BuildConfig::for_generators());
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
    run(&Source(source), &["a.proto"], parameter).unwrap_err()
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
fn full_runtime() {
    // Arrange
    let files = ["shop.proto", "legacy.proto"];

    // Act
    let generated = run(&Protos, &files, "").unwrap();

    // Assert
    assert_expected(&generated, "default");
}

#[test]
fn code_for_other_platforms_and_a_list_of_files() {
    // Arrange
    let files = ["shop.proto"];

    // Act
    let generated = run(
        &Protos,
        &files,
        "lite,no_jvm_dsl,output_list_file=files.txt",
    )
    .unwrap();

    // Assert
    assert_expected(&generated, "multiplatform");
}

#[test]
fn unknown_options_are_refused() {
    // Arrange
    let source = r#"syntax = "proto3";"#;

    // Act
    let error = error_of(source, "bootstrap");

    // Assert
    assert_eq!(error, "a.proto: Unknown generator option: bootstrap");
}

#[test]
fn mutable_messages_are_refused() {
    // Arrange
    let source = r#"syntax = "proto3";"#;

    // Act
    let error = error_of(source, "mutable");

    // Assert
    assert_eq!(error, "a.proto: Mutable not supported by Kotlin generator");
}
