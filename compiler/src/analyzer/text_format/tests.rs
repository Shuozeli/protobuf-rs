use super::*;
use crate::analyzer::pool::{DescriptorPool, FieldId, MessageId};
use crate::analyzer::{compile, BuildConfig, FileResolver};

const SCHEMA: &str = r#"
syntax = "proto2";
package demo;
message Item {
  optional int32 id = 1;
  repeated string tag = 2;
  map<string, int64> count = 3;
  optional group Extra = 4 { required bool on = 1; }
  oneof choice { float ratio = 5; Color color = 6; }
  reserved "old";
}
enum Color { RED = 0; BLUE = 1; }
"#;

struct Source;

impl FileResolver for Source {
    fn resolve(&self, _name: &str) -> Option<String> {
        Some(SCHEMA.to_string())
    }
}

struct Finder(DescriptorPool);

impl TypeFinder for Finder {
    fn pool(&self) -> &DescriptorPool {
        &self.0
    }

    fn find_extension(&mut self, _message: MessageId, _name: &str) -> Option<FieldId> {
        None
    }

    fn find_any_type(&mut self, _url_prefix: &str, _name: &str) -> Option<MessageId> {
        None
    }
}

fn parse_item(text: &str) -> Result<String, String> {
    let pool = compile(&["demo.proto"], &Source, BuildConfig::default()).pool;
    let message_type = pool.find_message("demo.Item").unwrap();
    let mut finder = Finder(pool);
    let (message, errors) = parse(&mut finder, message_type, text.as_bytes());
    match message {
        Some(message) => Ok(print(&finder.0, &message)),
        None => Err(errors[0].message.clone()),
    }
}

#[test]
fn prints_fields_by_number_and_map_entries_by_key() {
    // Arrange
    let text = "count { key: 'b' value: 2 } count { key: 'a' } tag: ['x', \"\\001\"] \
                old: { a: 1 } Extra { on: true } id: 7 color: BLUE";

    // Act
    let printed = parse_item(text);

    // Assert
    let expected = "id: 7\ntag: \"x\"\ntag: \"\\001\"\ncount {\n  key: \"a\"\n  value: 0\n}\n\
                    count {\n  key: \"b\"\n  value: 2\n}\nExtra {\n  on: true\n}\ncolor: BLUE\n";
    assert_eq!(printed.as_deref(), Ok(expected));
}

#[test]
fn reports_the_errors_of_the_reference_parser() {
    // Arrange
    let cases = [
        (
            "id: 1 id: 2",
            "Non-repeated field \"id\" is specified multiple times.",
        ),
        (
            "nope: 1",
            "Message type \"demo.Item\" has no field named \"nope\".",
        ),
        ("Extra { }", "Message missing required fields: extra.on"),
        (
            "color: GREEN",
            "Unknown enumeration value of \"GREEN\" for field \"color\".",
        ),
        ("id: 3000000000", "Integer out of range (3000000000)"),
        (
            "ratio: 1 color: RED",
            "Field \"color\" is specified along with field \"ratio\", another member of oneof \
             \"choice\".",
        ),
    ];

    for (text, expected) in cases {
        // Act
        let result = parse_item(text);

        // Assert
        assert_eq!(result, Err(expected.to_string()));
    }
}

#[test]
fn unknown_length_delimited_fields_are_shown_as_messages_when_possible() {
    // Arrange
    let bytes = [0x08, 0x05, 0x12, 0x02, 0x08, 0x01, 0x1a, 0x01, b'\n'];
    let fields = crate::schema::UnknownFieldSet::from_bytes(&bytes).unwrap();

    // Act
    let printed = print_unknown_fields(&fields);

    // Assert
    assert_eq!(printed, "1: 5\n2 {\n  1: 1\n}\n3: \"\\n\"\n");
}
