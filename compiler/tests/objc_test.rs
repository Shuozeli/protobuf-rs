//! Compares the generated code with that of the official compiler.
//!
//! The files in `expected` come from protoc 37.1. To recreate them, run this
//! in `tests` for each test, with its directory, parameter and files:
//!
//! ```text
//! protoc -Iprotos --objc_out=PARAMETER:expected/DIRECTORY FILE...
//! ```

use protoc_rs::analyzer::{compile, BuildConfig, CombinedResolver, FileResolver};
use protoc_rs::generator::Request;
use protoc_rs::languages::objc::generate;
use protoc_rs::schema::plugin::GeneratedFile;
use std::path::{Path, PathBuf};

fn tests_directory() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/languages/objc")
}

struct Directory(PathBuf);

impl FileResolver for Directory {
    fn resolve(&self, name: &str) -> Option<String> {
        std::fs::read_to_string(self.0.join(name)).ok()
    }
}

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
    let compiled = compile(files, &resolver, BuildConfig::default());
    assert!(!compiled.has_errors(), "{:?}", compiled.diagnostics);
    let response = generate(&Request {
        pool: &compiled.pool,
        files: &compiled.files,
        parameter,
    })?;
    Ok(response.file)
}

/// The error for a file with that source.
fn error_of(source: &'static str, parameter: &str) -> String {
    run(&Source(source), &["a.proto"], parameter).unwrap_err()
}

/// Generates code for files in `protos`.
fn generate_files(files: &[&str], parameter: &str) -> Vec<GeneratedFile> {
    let protos = Directory(tests_directory().join("protos"));
    run(&protos, files, parameter).unwrap()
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
    let files = [
        "features.proto",
        "dir/imported_types.proto",
        "editions.proto",
        "google/protobuf/timestamp.proto",
    ];

    // Act
    let generated = generate_files(&files, "");

    // Assert
    assert_expected(&generated, "default");
}

#[test]
fn extensions_as_functions() {
    // Arrange
    let parameter = "extension_generation_mode=c_function";

    // Act
    let generated = generate_files(&["features.proto"], parameter);

    // Assert
    assert_expected(&generated, "functions");
}

#[test]
fn extensions_as_functions_and_methods_with_package_prefixes() {
    // Arrange
    let parameter = "extension_generation_mode=migration,use_package_as_prefix=yes,\
                     package_as_prefix_forced_prefix=XY,runtime_import_prefix=lib";

    // Act
    let generated = generate_files(&["editions.proto"], parameter);

    // Assert
    assert_expected(&generated, "migration");
}

#[test]
fn forward_declarations_and_custom_options() {
    // Arrange
    let parameter = "headers_use_forward_declarations=yes,strip_custom_options=no,\
                     generate_for_named_framework=Kit";

    // Act
    let generated = generate_files(&["features.proto"], parameter);

    // Assert
    assert_expected(&generated, "forward_declarations");
}

#[test]
fn prefixes_and_frameworks_from_files() {
    // Arrange
    let mappings = tests_directory().join("mappings");
    let parameter = format!(
        "package_to_prefix_mappings_path={},named_framework_to_proto_path_mappings_path={}",
        mappings.join("prefixes.txt").display(),
        mappings.join("frameworks.txt").display(),
    );

    // Act
    let generated = generate_files(&["dir/imported_types.proto", "editions.proto"], &parameter);

    // Assert
    assert_expected(&generated, "mappings");
}

#[test]
fn one_source_for_each_class_without_comments() {
    // Arrange
    let parameter = "experimental_multi_source_generation=yes,\
                     experimental_strip_nonfunctional_codegen=yes";

    // Act
    let generated = generate_files(&["dir/imported_types.proto"], parameter);

    // Assert
    assert_expected(&generated, "multi_source");
}

#[test]
fn unknown_options_and_values_are_errors() {
    // Arrange
    let parameters = [
        "other=1",
        "require_prefixes=maybe",
        "use_package_as_prefix=1",
        "extension_generation_mode=x",
        "annotation_guard_name=G",
        "expected_prefixes_path=/does/not/exist",
    ];

    // Act
    let errors = parameters.map(|parameter| error_of("syntax = \"proto3\";", parameter));

    // Assert
    let expected = [
        "error: Unknown generator option: other",
        "error: Unknown value for require_prefixes: maybe",
        "error: Unknown use_package_as_prefix: 1",
        "error: Unknown value for extension_generation_mode. Expected one of 'c_function', \
         'class_based', or 'migration'. Got: x",
        "error: both annotation_guard_name and annotation_pragma_name must be set to output \
         annotations",
        "error: Unable to open \"/does/not/exist\", No such file or directory",
    ];
    assert_eq!(errors, expected);
}

#[test]
fn prefixes_with_other_characters_are_errors() {
    // Arrange
    let source = "syntax = \"proto3\"; option objc_class_prefix = \"A-B\";";

    // Act
    let error = error_of(source, "expected_prefixes_path=-");

    // Assert
    assert_eq!(
        error,
        "error: Invalid 'option objc_class_prefix = \"A-B\";' in 'a.proto'; it must contain only \
         letters, digits and '_'."
    );
}

#[test]
fn missing_prefixes_are_errors_if_required() {
    // Arrange
    let source = "syntax = \"proto3\";";

    // Act
    let error = error_of(source, "require_prefixes");

    // Assert
    assert_eq!(
        error,
        "error: 'a.proto' does not have a required 'option objc_class_prefix'."
    );
}

#[test]
fn names_without_letters_are_errors() {
    // Arrange
    let source = "syntax = \"proto3\"; message A { int32 _ = 1; }";

    // Act
    let error = error_of(source, "");

    // Assert
    assert_eq!(
        error,
        "error: got empty string for making TextFormat data, input: \"\", desired: \"_\"."
    );
}
