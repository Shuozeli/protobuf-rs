//! Compares the generated code with that of the official compiler.
//!
//! The files in `expected` come from protoc 37.1. To recreate them, run this
//! in `tests` for each test, with its parameter, directory and files:
//!
//! ```text
//! protoc -Iprotos --java_out=PARAMETER:expected/DIRECTORY FILE...
//! ```

use protoc_rs::analyzer::{compile, BuildConfig, CombinedResolver, FileResolver};
use protoc_rs::generator::Request;
use protoc_rs::languages::java::generate;
use protoc_rs::schema::plugin::GeneratedFile;
use std::path::{Path, PathBuf};

fn tests_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/languages/java")
}

/// The files in the directory `protos`.
struct Protos;

impl FileResolver for Protos {
    fn resolve(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(tests_directory().join("protos").join(name)).ok()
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
    let files = ["shop.proto", "legacy.proto", "editions.proto"];

    // Act
    let generated = run(&Protos, &files, "").unwrap();

    // Assert
    assert_expected(&generated, "default");
}

#[test]
fn lite_runtime() {
    // Arrange
    let files = ["shop.proto", "legacy.proto"];

    // Act
    let generated = run(&Protos, &files, "lite").unwrap();

    // Assert
    assert_expected(&generated, "lite");
}

#[test]
fn code_without_descriptors_and_a_list_of_files() {
    // Arrange
    let files = ["editions.proto"];

    // Act
    let generated = run(
        &Protos,
        &files,
        "experimental_strip_nonfunctional_codegen,output_list_file=files.txt",
    )
    .unwrap();

    // Assert
    assert_expected(&generated, "stripped");
}

#[test]
fn shared_code_alone_is_empty() {
    // Arrange
    let files = ["legacy.proto"];

    // Act
    let generated = run(&Protos, &files, "shared").unwrap();

    // Assert
    assert_eq!(generated, []);
}

#[test]
fn invalid_characters_in_names_are_refused() {
    // Arrange
    let source = r#"syntax = "proto3";
option java_package = "a;b";
option java_outer_classname = "C D";"#;

    // Act
    let error = error_of(source, "");

    // Assert
    assert_eq!(
        error,
        "a.proto: a.proto: java_package contains invalid characters (a;b)\n\
         a.proto: classname contains invalid characters (C D)\n"
    );
}

#[test]
fn a_type_with_the_name_of_the_file_class_is_refused() {
    // Arrange
    let source = r#"syntax = "proto3";
option java_outer_classname = "M";
message M {}"#;

    // Act
    let error = error_of(source, "");

    // Assert
    assert_eq!(error, "a.proto: a.proto: Cannot generate Java output because the file's outer class name, \"M\", \
         matches the name of one of the types declared inside it.  Please either rename the type \
         or use the java_outer_classname option to specify a different outer class name for the \
         .proto file.");
}

#[test]
fn an_enum_with_the_name_of_its_message_is_refused() {
    // Arrange
    let source = r#"syntax = "proto2";
message M { enum M { A = 1; } }"#;

    // Act
    let error = error_of(source, "");

    // Assert
    assert_eq!(
        error,
        "a.proto: a.proto: Cannot generate Java output because the enum \"M.M\" would be an enum \
         nested inside a class with the same name, which is not allowed in the Java language. \
         Please rename either the enum or containing message name.\n"
    );
}

#[test]
fn a_closed_large_enum_is_refused() {
    // Arrange
    let source = r#"edition = "2024";
import option "google/protobuf/java_features.proto";
option features.enum_type = CLOSED;
enum E { option features.(pb.java).large_enum = true; A = 0; }"#;

    // Act
    let error = error_of(source, "");

    // Assert
    assert_eq!(
        error,
        "a.proto: E is a closed enum and can not be used with the large_enum feature.  Please \
         migrate to an open enum first, which is a better fit for extremely large enums.\n"
    );
}

#[test]
fn a_closed_enum_without_presence_is_refused() {
    // Arrange
    let source = r#"edition = "2023";
import "google/protobuf/java_features.proto";
message M {
  E e = 1 [features.field_presence = IMPLICIT, features.(pb.java).legacy_closed_enum = true];
}
enum E { A = 0; }"#;

    // Act
    let error = error_of(source, "");

    // Assert
    assert_eq!(
        error,
        "a.proto: Field M.e has a closed enum type with implicit presence.\n"
    );
}

#[test]
fn the_feature_for_nesting_is_refused_on_nested_types() {
    // Arrange
    let source = r#"edition = "2024";
import option "google/protobuf/java_features.proto";
message M { message N { option features.(pb.java).nest_in_file_class = YES; } }"#;

    // Act
    let error = error_of(source, "");

    // Assert
    assert_eq!(
        error,
        "a.proto: Feature pb.java.nest_in_file_class only applies to top-level types and is not \
         allowed to be set on the nested type: M.N"
    );
}

#[test]
fn unknown_options_are_refused() {
    // Arrange
    let source = r#"syntax = "proto3";"#;

    // Act
    let error = error_of(source, "foo");

    // Assert
    assert_eq!(error, "a.proto: Unknown generator option: foo");
}

#[test]
fn the_lite_runtime_has_no_mutable_messages() {
    // Arrange
    let source = r#"syntax = "proto3";"#;

    // Act
    let error = error_of(source, "mutable,lite");

    // Assert
    assert_eq!(
        error,
        "a.proto: lite runtime generator option cannot be used with mutable API."
    );
}

#[test]
fn annotations_are_refused() {
    // Arrange
    let source = r#"syntax = "proto3";"#;

    // Act
    let error = error_of(source, "annotate_code");

    // Assert
    assert_eq!(
        error,
        "a.proto: The generator option annotate_code is not supported yet."
    );
}
