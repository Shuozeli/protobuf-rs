//! Properties of messages and files that decide which code they get.

use crate::analyzer::pool::{FieldId, FileId, Message, MessageId};
use crate::schema::OptimizeMode;

use crate::languages::cpp::context::Context;

const WELL_KNOWN_FILES: &[&str] = &[
    "google/protobuf/any.proto",
    "google/protobuf/api.proto",
    "google/protobuf/compiler/plugin.proto",
    "google/protobuf/descriptor.proto",
    "google/protobuf/duration.proto",
    "google/protobuf/empty.proto",
    "google/protobuf/field_mask.proto",
    "google/protobuf/source_context.proto",
    "google/protobuf/struct.proto",
    "google/protobuf/timestamp.proto",
    "google/protobuf/type.proto",
    "google/protobuf/wrappers.proto",
];

impl Context<'_> {
    /// All messages of a file, nested ones before the message they are in.
    pub fn messages_in_file(&self, file: FileId) -> Vec<MessageId> {
        let mut messages = Vec::new();
        for message in &self.pool[file].messages {
            self.add_nested_first(*message, &mut messages);
        }
        messages
    }

    fn add_nested_first(&self, message: MessageId, out: &mut Vec<MessageId>) {
        for nested in &self.pool[message].nested {
            self.add_nested_first(*nested, out);
        }
        out.push(message);
    }

    fn any_message(&self, file: FileId, matches: impl Fn(&Message) -> bool) -> bool {
        let messages = self.messages_in_file(file);
        messages.iter().any(|message| matches(&self.pool[*message]))
    }

    /// Whether a field that is not an extension has a property.
    pub fn any_field(&self, file: FileId, matches: impl Fn(FieldId) -> bool) -> bool {
        self.any_message(file, |message| {
            message.fields.iter().any(|field| matches(*field))
        })
    }

    pub fn is_well_known_file(&self, file: FileId) -> bool {
        WELL_KNOWN_FILES.contains(&self.pool[file].name.as_str())
    }

    pub fn is_any_file(&self, file: FileId) -> bool {
        self.pool[file].name == "google/protobuf/any.proto"
    }

    /// Whether the message is `google.protobuf.Any`.
    pub fn is_any(&self, message: MessageId) -> bool {
        let node = &self.pool[message];
        node.name == "Any" && self.is_any_file(node.file)
    }

    /// Whether the file is the one that describes descriptors.
    pub fn declares_file_descriptor(&self, file: FileId) -> bool {
        let mut messages = self.pool[file].messages.iter();
        self.namespace(file) == "::google::protobuf"
            && messages.any(|message| self.pool[*message].name == "FileDescriptorProto")
    }

    /// Lite files have no code for map entries.
    pub fn generates_class(&self, message: MessageId) -> bool {
        !self.pool.is_map_entry(message) || self.has_descriptor_methods(self.pool[message].file)
    }

    /// Whether the runtime has a base class with everything the message needs.
    pub fn has_simple_base_class(&self, message: MessageId) -> bool {
        let node = &self.pool[message];
        self.has_descriptor_methods(node.file)
            && node.extension_ranges.is_empty()
            && !self.inject_field_listener_events
            && node.fields.is_empty()
    }

    /// Whether calls to the message are reported to a listener.
    pub fn has_tracker(&self, message: MessageId) -> bool {
        self.inject_field_listener_events
            && self.declared_optimize_mode(self.pool[message].file) != OptimizeMode::LiteRuntime
            && !self.pool.is_map_entry(message)
    }

    /// Whether something has to run after a message has been parsed.
    pub fn needs_post_loop_handler(&self, message: MessageId) -> bool {
        let forbidden = &self.options.forbidden_field_listener_events;
        self.has_tracker(message) && !forbidden.contains("deserialize")
    }
}
