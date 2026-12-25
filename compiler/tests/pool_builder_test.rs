//! Adds files to a pool one by one, as programs that do not read sources do.

use protoc_rs::analyzer::problem::{FileDatabase, Problem};
use protoc_rs::analyzer::{BuildConfig, ExtensionDeclarations, PoolBuilder};
use protoc_rs::schema::FileDescriptorProto;

/// Has no files, and keeps the messages.
#[derive(Default)]
struct Problems(Vec<Problem>);

impl FileDatabase for Problems {
    fn find_file(&mut self, _name: &str, _report_missing: bool) -> Option<FileDescriptorProto> {
        None
    }

    fn has_files(&self) -> bool {
        false
    }

    fn report(&mut self, problem: Problem) {
        self.0.push(problem);
    }
}

fn parse(name: &str, source: &str) -> FileDescriptorProto {
    let mut file = protoc_rs::parser::parse_file(source.as_bytes()).file;
    file.name = Some(name.to_string());
    file
}

/// Adds the files and returns the messages.
fn problems_of(files: &[FileDescriptorProto], declarations: ExtensionDeclarations) -> Vec<Problem> {
    let mut problems = Problems::default();
    let mut builder = PoolBuilder::new(&mut problems, BuildConfig::new(declarations));
    for file in files {
        builder.add_file(file);
    }
    problems.0
}

#[test]
fn imports_have_to_be_in_the_pool() {
    // Arrange
    let file = parse("a.proto", "syntax = \"proto3\"; import \"b.proto\";");

    // Act
    let problems = problems_of(&[file], ExtensionDeclarations::CheckCustom);

    // Assert
    let messages: Vec<_> = problems.iter().map(|p| p.message.as_str()).collect();
    assert_eq!(messages, ["Import \"b.proto\" has not been loaded."]);
}

#[test]
fn problems_name_what_they_are_about() {
    // Arrange
    let source = "syntax = \"proto3\"; package p; enum E { A = 1; }";
    let file = parse("a.proto", source);

    // Act
    let problems = problems_of(&[file], ExtensionDeclarations::CheckCustom);

    // Assert
    let subjects: Vec<_> = problems.iter().map(|p| p.subject.as_deref()).collect();
    assert_eq!(subjects, [Some("p.E")]);
}

#[test]
fn extensions_of_descriptor_messages_are_only_checked_with_all_others() {
    // Arrange
    let descriptor = "syntax = \"proto2\"; package p; message M { extensions 1 to 5 \
                      [declaration = { number: 1 full_name: \".p.a\" type: \"int32\" }]; }";
    let extension = "syntax = \"proto2\"; package p; \
                     import \"google/protobuf/descriptor.proto\"; \
                     extend M { optional int32 b = 1; }";
    let files = [
        parse("google/protobuf/descriptor.proto", descriptor),
        parse("b.proto", extension),
    ];

    // Act
    let counts = [
        ExtensionDeclarations::Ignore,
        ExtensionDeclarations::CheckCustom,
        ExtensionDeclarations::CheckAll,
    ]
    .map(|declarations| problems_of(&files, declarations).len());

    // Assert
    assert_eq!(counts, [0, 0, 1]);
}
