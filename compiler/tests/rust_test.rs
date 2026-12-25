//! Compares generated files with those that the official `protoc` 37.1 wrote
//! to `tests/languages/rust/expected`. To create them again, run this in `tests/languages/rust/protos`:
//!
//! ```text
//! options=experimental-codegen=enabled,kernel
//! protoc -I. --rust_out=$options=upb:../expected/upb \
//!     shop/item.proto shop/order.proto
//! protoc -I. --rust_out=$options=cpp:../expected/cpp \
//!     shop/item.proto shop/order.proto
//! protoc -I. --rust_out=$options=cpp,annotate_code=true:../expected/annotated \
//!     note.proto
//! protoc -I. --rust_out=$options=upb,crate_mapping=crates.txt:../expected/mapped \
//!     shop/order.proto
//! ```

use std::path::{Path, PathBuf};

use protoc_rs::analyzer::{compile, BuildConfig, CombinedResolver, FileResolver};
use protoc_rs::generator::Request;
use protoc_rs::languages::rust::generate;

fn directory(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("tests/languages/rust")
        .join(name)
}

struct Protos;

impl FileResolver for Protos {
    fn resolve(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(directory("protos").join(name)).ok()
    }
}

struct Source(&'static str);

impl FileResolver for Source {
    fn resolve(&self, name: &str) -> Option<String> {
        (name == "a.proto").then(|| self.0.to_string())
    }
}

type Files = Vec<(String, String)>;

/// Names and texts of the generated files, or an error.
fn run(resolver: &dyn FileResolver, files: &[&str], parameter: &str) -> Result<Files, String> {
    let resolver = CombinedResolver::new(resolver);
    let compilation = compile(files, &resolver, BuildConfig::default());
    assert!(!compilation.has_errors(), "{:?}", compilation.diagnostics);
    let response = generate(&Request {
        pool: &compilation.pool,
        files: &compilation.files,
        parameter,
    })?;
    let files = response.file.into_iter().map(|file| {
        let content = String::from_utf8(file.content.unwrap()).unwrap();
        (file.name.unwrap(), content)
    });
    Ok(files.collect())
}

fn expected(directory_name: &str, names: &[&str]) -> Result<Files, String> {
    let directory = directory("expected").join(directory_name);
    let files = names.iter().map(|name| {
        let text = std::fs::read_to_string(directory.join(name)).unwrap();
        (name.to_string(), text)
    });
    Ok(files.collect())
}

/// Runs the generator for a small file with one message.
fn error_with_parameter(parameter: &str) -> String {
    let source = Source("syntax = \"proto3\"; message A {}");
    run(&source, &["a.proto"], parameter).unwrap_err()
}

#[test]
fn files_for_upb_have_tables_and_descriptors() {
    // Arrange
    let names = [
        "shop/item.u.pb.rs",
        "shop/generated.rs",
        "shop/order.u.pb.rs",
    ];
    let expected = expected("upb", &names);

    // Act
    let files = run(
        &Protos,
        &["shop/item.proto", "shop/order.proto"],
        "experimental-codegen=enabled,kernel=upb",
    );

    // Assert
    assert_eq!(files, expected);
}

#[test]
fn files_for_cpp_come_with_c_functions() {
    // Arrange
    let names = [
        "shop/item.c.pb.rs",
        "shop/generated.rs",
        "shop/item.pb.thunks.cc",
        "shop/order.c.pb.rs",
        "shop/order.pb.thunks.cc",
    ];
    let expected = expected("cpp", &names);

    // Act
    let files = run(
        &Protos,
        &["shop/item.proto", "shop/order.proto"],
        "experimental-codegen=enabled,kernel=cpp",
    );

    // Assert
    assert_eq!(files, expected);
}

#[test]
fn annotations_say_which_names_come_from_which_element() {
    // Arrange
    let expected = expected(
        "annotated",
        &["note.c.pb.rs", "generated.rs", "note.pb.thunks.cc"],
    );

    // Act
    let files = run(
        &Protos,
        &["note.proto"],
        "experimental-codegen=enabled,kernel=cpp,annotate_code=true",
    );

    // Assert
    assert_eq!(files, expected);
}

#[test]
fn types_of_other_crates_have_the_mapped_crate_name() {
    // Arrange
    let expected = expected("mapped", &["shop/order.u.pb.rs", "shop/generated.rs"]);
    let mapping = directory("protos").join("crates.txt");
    let mapping = mapping.display();

    // Act
    let files = run(
        &Protos,
        &["shop/order.proto"],
        &format!("experimental-codegen=enabled,kernel=upb,crate_mapping={mapping}"),
    );

    // Assert
    assert_eq!(files, expected);
}

#[test]
fn imports_from_unknown_crates_are_rejected() {
    // Arrange
    let parameter = "experimental-codegen=enabled,kernel=upb";

    // Act
    let result = run(&Protos, &["shop/order.proto"], parameter);

    // Assert
    let expected = "shop/order.proto: Path shop/item.proto not found in crate mapping. \
                    Generate it together with this file or name its crate in the file given \
                    with 'crate_mapping='.";
    assert_eq!(result, Err(expected.to_string()));
}

#[test]
fn json_names_that_the_runtime_cannot_load_are_rejected() {
    // Arrange
    let source =
        Source("syntax = \"proto2\"; message A { optional int32 a_b = 1; optional int32 aB = 2; }");
    let parameter = "experimental-codegen=enabled,kernel=upb";

    // Act
    let result = run(&source, &["a.proto"], parameter);

    // Assert
    let expected = "a.proto: Cannot load the descriptors of a.proto: duplicate json_name (aB)";
    assert_eq!(result, Err(expected.to_string()));
}

#[test]
fn enum_values_without_letters_are_rejected() {
    // Arrange
    let source = Source("syntax = \"proto3\"; enum E { _ = 0; }");
    let parameter = "experimental-codegen=enabled,kernel=upb";

    // Act
    let result = run(&source, &["a.proto"], parameter);

    // Assert
    let expected = "a.proto: Enum value _ has no letters for its name in Rust.";
    assert_eq!(result, Err(expected.to_string()));
}

#[test]
fn experimental_code_needs_an_option() {
    // Arrange
    let parameter = "kernel=upb";

    // Act
    let error = error_with_parameter(parameter);

    // Assert
    let expected =
        "a.proto: The Rust codegen is highly experimental. Future versions will break existing \
                    code. Use at your own risk. You can opt-in by passing \
                    'experimental-codegen=enabled' to '--rust_opt'.";
    assert_eq!(error, expected);
}

#[test]
fn missing_kernels_are_rejected() {
    // Arrange
    let parameter = "experimental-codegen=enabled";

    // Act
    let error = error_with_parameter(parameter);

    // Assert
    let expected = "a.proto: Mandatory option `kernel` missing, please specify `cpp` or `upb`.";
    assert_eq!(error, expected);
}

#[test]
fn unknown_kernels_are_rejected() {
    // Arrange
    let parameter = "experimental-codegen=enabled,kernel=x";

    // Act
    let error = error_with_parameter(parameter);

    // Assert
    let expected = "a.proto: Unknown kernel `x`, please specify `cpp` or `upb`.";
    assert_eq!(error, expected);
}

#[test]
fn missing_mapping_files_are_rejected() {
    // Arrange
    let parameter = "experimental-codegen=enabled,kernel=upb,crate_mapping=missing";

    // Act
    let error = error_with_parameter(parameter);

    // Assert
    let expected = "a.proto: Could not open file";
    assert_eq!(error, expected);
}
