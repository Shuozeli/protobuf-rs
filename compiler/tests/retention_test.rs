//! Tests for removing options that are only meant to be seen in source files.

use protoc_rs::analyzer::{
    compile, strip_source_retention_options, BuildConfig, CombinedResolver, FileResolver,
};
use protoc_rs::schema::{ExtensionRangeOptions, FileDescriptorProto};

/// A copy of the messages that descriptors consist of, with an option for
/// source files.
const DESCRIPTOR: &str = r#"
syntax = "proto2";

package google.protobuf;

message FileDescriptorProto {
  optional string name = 1;
  repeated DescriptorProto message_type = 4;
}

message DescriptorProto {
  message ExtensionRange {
    optional ExtensionRangeOptions options = 3;
  }

  optional string name = 1;
  repeated ExtensionRange extension_range = 5;
}

message ExtensionRangeOptions {
  optional int32 verification = 3 [retention = RETENTION_SOURCE];

  extensions 1000 to max [verification = 1];
}
"#;

struct Files<'a>(&'a [(&'a str, &'a str)]);

impl FileResolver for Files<'_> {
    fn resolve(&self, name: &str) -> Option<String> {
        let mut files = self.0.iter();
        let file = files.find(|(known, _)| *known == name);
        file.map(|(_, text)| text.to_string())
    }
}

fn stripped(name: &str, files: &[(&str, &str)]) -> FileDescriptorProto {
    let files = Files(files);
    let resolver = CombinedResolver::new(&files);
    let compilation = compile(&[name], &resolver, BuildConfig::default());
    assert!(!compilation.has_errors(), "{:?}", compilation.diagnostics);
    let mut proto = compilation.pool.file_proto(compilation.files[0]);
    strip_source_retention_options(&compilation.pool, &mut proto);
    proto
}

fn range_options(file: &FileDescriptorProto) -> Vec<&Option<ExtensionRangeOptions>> {
    let ranges = file.message_type.iter().flat_map(|m| &m.extension_range);
    ranges.map(|range| &range.options).collect()
}

#[test]
fn options_without_anything_left_are_removed() {
    // Arrange
    let source =
        "syntax = \"proto2\"; message A { extensions 1 to 2 [verification = UNVERIFIED]; }";

    // Act
    let file = stripped("a.proto", &[("a.proto", source)]);

    // Assert
    assert_eq!(range_options(&file), [&None]);
}

#[test]
fn empty_options_stay_if_the_messages_are_from_a_copy_of_the_descriptor_file() {
    // Arrange
    let files = &[("descriptor.proto", DESCRIPTOR)];

    // Act
    let file = stripped("descriptor.proto", files);

    // Assert
    let empty = Some(ExtensionRangeOptions::default());
    assert_eq!(range_options(&file), [&empty]);
}
