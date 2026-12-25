//! Compares generated modules with those that the official `protoc` 37.1 wrote
//! to `tests/languages/python/expected`. To create them again, run this in `tests/languages/python/protos`:
//!
//! ```text
//! protoc -I. --python_out=../expected --pyi_out=../expected \
//!     lambda.proto shop/order.proto shop/import/all.proto shop/types-v1.proto
//! protoc -I../small_descriptor --python_out=../expected \
//!     google/protobuf/descriptor.proto
//! ```

use std::path::{Path, PathBuf};

use protoc_rs::analyzer::{compile, BuildConfig, CombinedResolver, FileResolver};
use protoc_rs::generator::{Generate, Request};
use protoc_rs::languages::python::{generate, generate_pyi};
use protoc_rs::schema::plugin::CodeGeneratorResponse;

fn directory(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/languages/python")
        .join(name)
}

/// Files in a directory of the tests.
struct TestFiles(&'static str);

impl FileResolver for TestFiles {
    fn resolve(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(directory(self.0).join(name)).ok()
    }
}

const PROTOS: TestFiles = TestFiles("protos");

struct Source<'a>(&'a str);

impl FileResolver for Source<'_> {
    fn resolve(&self, name: &str) -> Option<String> {
        (name == "google/protobuf/descriptor.proto").then(|| self.0.to_string())
    }
}

fn run(
    generate: Generate,
    resolver: &dyn FileResolver,
    file: &str,
    parameter: &str,
) -> Result<CodeGeneratorResponse, String> {
    let resolver = CombinedResolver::new(resolver);
    let compilation = compile(&[file], &resolver, BuildConfig::default());
    assert!(!compilation.has_errors(), "{:?}", compilation.diagnostics);
    generate(&Request {
        pool: &compilation.pool,
        files: &compilation.files,
        parameter,
    })
}

/// Names and texts of the generated files.
fn generated(generate: Generate, file: &str, parameter: &str) -> Vec<(String, String)> {
    let response = run(generate, &PROTOS, file, parameter).unwrap();
    let files = response.file.into_iter().map(|file| {
        let content = String::from_utf8(file.content.unwrap()).unwrap();
        (file.name.unwrap(), content)
    });
    files.collect()
}

fn expected(name: &str) -> (String, String) {
    let text = std::fs::read_to_string(directory("expected").join(name)).unwrap();
    (name.to_string(), text)
}

#[test]
fn module_has_options_services_and_places_of_all_types() {
    // Arrange
    let expected = expected("shop/order_pb2.py");

    // Act
    let files = generated(generate, "shop/order.proto", "");

    // Assert
    assert_eq!(files, [expected]);
}

#[test]
fn module_imports_names_with_keywords_through_importlib() {
    // Arrange
    let expected = expected("lambda_pb2.py");

    // Act
    let files = generated(generate, "lambda.proto", "");

    // Assert
    assert_eq!(files, [expected]);
}

#[test]
fn module_makes_public_imports_available() {
    // Arrange
    let expected = expected("shop/import/all_pb2.py");

    // Act
    let files = generated(generate, "shop/import/all.proto", "");

    // Assert
    assert_eq!(files, [expected]);
}

#[test]
fn dashes_in_file_names_become_underscores() {
    // Arrange
    let expected = expected("shop/types_v1_pb2.py");

    // Act
    let files = generated(generate, "shop/types-v1.proto", "");

    // Assert
    assert_eq!(files, [expected]);
}

#[test]
fn module_for_descriptor_proto_creates_descriptors_without_a_parser() {
    // Arrange
    let (name, expected) = expected("google/protobuf/descriptor_pb2.py");
    let resolver = TestFiles("small_descriptor");

    // Act
    let response = run(generate, &resolver, "google/protobuf/descriptor.proto", "");

    // Assert
    let mut files = response.unwrap().file;
    let file = files.pop().unwrap();
    assert_eq!(file.name, Some(name));
    assert_eq!(String::from_utf8(file.content.unwrap()).unwrap(), expected);
}

#[test]
fn stub_has_types_of_messages_enums_and_services() {
    // Arrange
    let expected = expected("shop/order_pb2.pyi");

    // Act
    let files = generated(generate_pyi, "shop/order.proto", "");

    // Assert
    assert_eq!(files, [expected]);
}

#[test]
fn stub_leaves_out_fields_that_are_keywords() {
    // Arrange
    let expected = expected("lambda_pb2.pyi");

    // Act
    let files = generated(generate_pyi, "lambda.proto", "");

    // Assert
    assert_eq!(files, [expected]);
}

#[test]
fn stub_has_names_of_public_imports() {
    // Arrange
    let expected = expected("shop/import/all_pb2.pyi");

    // Act
    let files = generated(generate_pyi, "shop/import/all.proto", "");

    // Assert
    assert_eq!(files, [expected]);
}

#[test]
fn module_option_pyi_out_adds_the_stub() {
    // Arrange
    let expected = [
        expected("shop/types_v1_pb2.pyi"),
        expected("shop/types_v1_pb2.py"),
    ];

    // Act
    let files = generated(generate, "shop/types-v1.proto", "pyi_out,annotate_code");

    // Assert
    assert_eq!(files, expected);
}

#[test]
fn stub_can_have_another_file_name() {
    // Arrange
    let (_, expected) = expected("lambda_pb2.pyi");

    // Act
    let files = generated(generate_pyi, "lambda.proto", "out/other.pyi");

    // Assert
    assert_eq!(files, [("out/other.pyi".to_string(), expected)]);
}

#[test]
fn stripped_stub_does_not_import_features_of_other_languages() {
    // Arrange
    let (name, expected) = expected("shop/order_pb2.pyi");
    let import = "from google.protobuf import cpp_features_pb2 as _cpp_features_pb2\n";
    let stripped = expected.replace(import, "");

    // Act
    let files = generated(
        generate_pyi,
        "shop/order.proto",
        "experimental_strip_nonfunctional_codegen",
    );

    // Assert
    assert_eq!(files, [(name, stripped)]);
}

#[test]
fn module_reports_the_last_unknown_option() {
    // Arrange
    let parameter = "first=1,pyi_out,second";

    // Act
    let result = run(generate, &PROTOS, "lambda.proto", parameter);

    // Assert
    let error = "lambda.proto: Unknown generator option: second";
    assert_eq!(result.unwrap_err(), error);
}

#[test]
fn stub_reports_the_first_unknown_option() {
    // Arrange
    let parameter = "first=1,second";

    // Act
    let result = run(generate_pyi, &PROTOS, "lambda.proto", parameter);

    // Assert
    let error = "lambda.proto: Unknown generator option: first";
    assert_eq!(result.unwrap_err(), error);
}

#[test]
fn descriptor_proto_without_features_is_an_error() {
    // Arrange
    let source = Source("syntax = \"proto2\"; package google.protobuf; message Other {}");

    // Act
    let result = run(generate, &source, "google/protobuf/descriptor.proto", "");

    // Assert
    let error = "google/protobuf/descriptor.proto: Malformed descriptor.proto doesn't contain \
                 google.protobuf.FeatureSet";
    assert_eq!(result.unwrap_err(), error);
}
