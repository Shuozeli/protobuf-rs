//! Which runtime and how much code a file asks for.

use crate::analyzer::dynamic::{DynamicMessage, Value};
use crate::analyzer::pool::{FileId, Symbol};
use crate::schema::{DescriptorMessage, FileDescriptorProto, OptimizeMode};

use crate::languages::cpp::context::Context;
use crate::languages::cpp::options::EnforcedMode;

impl Context<'_> {
    pub fn optimize_mode(&self, file: FileId) -> OptimizeMode {
        if let Some(known) = self.optimize_modes.borrow().get(&file) {
            return *known;
        }
        let mode = self.find_optimize_mode(file);
        self.optimize_modes.borrow_mut().insert(file, mode);
        mode
    }

    /// The mode the file asks for, whatever is enforced.
    pub fn declared_optimize_mode(&self, file: FileId) -> OptimizeMode {
        let options = self.pool[file].settings.options.as_ref();
        let mode = options.and_then(|options| options.optimize_for);
        mode.unwrap_or(OptimizeMode::Speed)
    }

    pub fn is_lite(&self, file: FileId) -> bool {
        self.optimize_mode(file) == OptimizeMode::LiteRuntime
    }

    /// Whether messages have generated parsing and serialization code.
    pub fn has_generated_methods(&self, file: FileId) -> bool {
        self.optimize_mode(file) != OptimizeMode::CodeSize
    }

    /// Whether messages have descriptors and reflection.
    pub fn has_descriptor_methods(&self, file: FileId) -> bool {
        !self.is_lite(file)
    }

    pub fn has_generic_services(&self, file: FileId) -> bool {
        let options = self.pool[file].settings.options.as_ref();
        !self.pool[file].services.is_empty()
            && !self.is_lite(file)
            && options.is_some_and(|options| options.cc_generic_services == Some(true))
    }

    pub fn uses_implicit_weak_fields(&self, file: FileId) -> bool {
        self.options.implicit_weak_fields && self.is_lite(file)
    }

    fn find_optimize_mode(&self, file: FileId) -> OptimizeMode {
        let declared = self.declared_optimize_mode(file);
        match self.options.enforced_mode {
            EnforcedMode::Speed => OptimizeMode::Speed,
            EnforcedMode::LiteRuntime => OptimizeMode::LiteRuntime,
            EnforcedMode::CodeSize if declared == OptimizeMode::LiteRuntime => declared,
            EnforcedMode::None if declared != OptimizeMode::CodeSize => declared,
            EnforcedMode::CodeSize | EnforcedMode::None => {
                match self.needs_own_code_for_options(file) {
                    true => OptimizeMode::Speed,
                    false => OptimizeMode::CodeSize,
                }
            }
        }
    }

    /// Whether the options of a file are messages from the same file. Their
    /// parsers are needed to build the descriptors, which reflection needs.
    fn needs_own_code_for_options(&self, file: FileId) -> bool {
        if self.pool[file].name == "google/protobuf/descriptor.proto" {
            return true;
        }
        let Some(Symbol::Message(file_type)) =
            self.pool.find_symbol(FileDescriptorProto::FULL_NAME)
        else {
            return false;
        };
        let bytes = self.pool.file_proto(file).to_bytes();
        let proto = DynamicMessage::from_bytes(self.pool, file_type, &bytes);
        proto.is_ok_and(|proto| self.has_extension_from(&proto, file))
    }

    fn has_extension_from(&self, message: &DynamicMessage, file: FileId) -> bool {
        message.present_fields(self.pool).into_iter().any(|field| {
            let node = &self.pool[field.field];
            let Some(message_type) = node.message_type else {
                return false;
            };
            let is_inside = |value: &Value| match value {
                Value::Message(value) => self.has_extension_from(value, file),
                _ => false,
            };
            node.is_extension && self.pool[message_type].file == file
                || field.values.iter().any(is_inside)
        })
    }
}
