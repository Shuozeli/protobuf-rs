//! Compares generated files with those that the official `protoc` 37.1 wrote
//! to `tests/languages/ruby/expected`. To create them again, run this in `tests/languages/ruby/protos`:
//!
//! ```text
//! protoc -I. --ruby_out=../expected --rbs_out=../expected \
//!     common.proto orders.proto plain.proto
//! ```

use std::path::{Path, PathBuf};

use protoc_rs::analyzer::{compile, BuildConfig, CombinedResolver, FileResolver};
use protoc_rs::generator::{Generate, Request};
use protoc_rs::languages::ruby::{generate, generate_rbs};
use protoc_rs::schema::plugin::CodeGeneratorResponse;

fn directory(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/languages/ruby")
        .join(name)
}

struct TestProtos;

impl FileResolver for TestProtos {
    fn resolve(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(directory("protos").join(name)).ok()
    }
}

struct Source<'a>(&'a str);

impl FileResolver for Source<'_> {
    fn resolve(&self, name: &str) -> Option<String> {
        (name == "a.proto").then(|| self.0.to_string())
    }
}

fn run(
    generate: Generate,
    resolver: &dyn FileResolver,
    file: &str,
) -> Result<CodeGeneratorResponse, String> {
    let resolver = CombinedResolver::new(resolver);
    let compilation = compile(&[file], &resolver, BuildConfig::default());
    assert!(!compilation.has_errors(), "{:?}", compilation.diagnostics);
    generate(&Request {
        pool: &compilation.pool,
        files: &compilation.files,
        parameter: "",
    })
}

/// Name and text of the only generated file.
fn generated(generate: Generate, resolver: &dyn FileResolver, file: &str) -> (String, String) {
    let mut response = run(generate, resolver, file).unwrap();
    let file = response.file.pop().unwrap();
    assert!(response.file.is_empty());
    let content = String::from_utf8(file.content.unwrap()).unwrap();
    (file.name.unwrap(), content)
}

fn expected(name: &str) -> (String, String) {
    let text = std::fs::read_to_string(directory("expected").join(name)).unwrap();
    (name.to_string(), text)
}

#[test]
fn code_uses_the_package_for_ruby() {
    // Arrange
    let expected = expected("orders_pb.rb");

    // Act
    let file = generated(generate, &TestProtos, "orders.proto");

    // Assert
    assert_eq!(file, expected);
}

#[test]
fn code_turns_packages_and_names_into_constants() {
    // Arrange
    let expected = expected("common_pb.rb");

    // Act
    let file = generated(generate, &TestProtos, "common.proto");

    // Assert
    assert_eq!(file, expected);
}

#[test]
fn code_without_package_has_no_modules() {
    // Arrange
    let expected = expected("plain_pb.rb");

    // Act
    let file = generated(generate, &TestProtos, "plain.proto");

    // Assert
    assert_eq!(file, expected);
}

#[test]
fn signatures_have_all_field_types_and_comments() {
    // Arrange
    let expected = expected("orders_pb.rbs");

    // Act
    let file = generated(generate_rbs, &TestProtos, "orders.proto");

    // Assert
    assert_eq!(file, expected);
}

#[test]
fn signatures_have_aliases_and_nested_types() {
    // Arrange
    let expected = expected("common_pb.rbs");

    // Act
    let file = generated(generate_rbs, &TestProtos, "common.proto");

    // Assert
    assert_eq!(file, expected);
}

#[test]
fn signatures_without_package_have_no_modules() {
    // Arrange
    let expected = expected("plain_pb.rbs");

    // Act
    let file = generated(generate_rbs, &TestProtos, "plain.proto");

    // Assert
    assert_eq!(file, expected);
}

#[test]
fn package_with_dots_is_converted_like_a_proto_package() {
    // Arrange
    let source =
        Source("syntax = \"proto3\"; option ruby_package = \"foo_bar.Baz\"; enum E { A = 0; }");

    // Act
    let (_, text) = generated(generate, &source, "a.proto");

    // Assert
    assert!(
        text.contains("\nmodule FooBar\n  module Baz\n    E = "),
        "{text}"
    );
}

#[test]
fn package_that_could_contain_code_is_an_error() {
    // Arrange
    let source = Source("syntax = \"proto3\"; option ruby_package = \"A;B\";");

    // Act
    let result = run(generate, &source, "a.proto");

    // Assert
    let error = "a.proto: Invalid character in ruby_package option: character ';' is not allowed \
                 because it could enable code injection.";
    assert_eq!(result.unwrap_err(), error);
}
