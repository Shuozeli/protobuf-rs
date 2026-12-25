//! The parameters of `--cpp_out`.

use std::collections::BTreeSet;

use protoc_rs_generator::parse_parameter;

/// Which runtime to use, whatever the files say.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum EnforcedMode {
    #[default]
    None,
    Speed,
    CodeSize,
    LiteRuntime,
}

#[derive(Debug, Default)]
pub struct Options {
    pub dllexport_decl: String,
    pub enforced_mode: EnforcedMode,
    pub implicit_weak_fields: bool,
    /// How many source files to write for implicit weak fields. With 0 it is
    /// as many as there are messages and extensions.
    pub source_file_count: usize,
    pub proto_header: bool,
    /// Write which element every name in the headers is for.
    pub annotate_headers: bool,
    /// Write that into the headers and not into files next to them.
    pub inline_annotations: bool,
    pub annotation_pragma: String,
    pub annotation_guard: String,
    pub annotate_accessors: bool,
    pub inject_field_listener_events: bool,
    /// Files that get listener events anyway.
    pub field_listener_files: Vec<String>,
    pub forbidden_field_listener_events: BTreeSet<String>,
    pub strip_nonfunctional_code: bool,
    pub use_micro_strings: bool,
}

impl Options {
    pub fn parse(parameter: &str) -> Result<Self, String> {
        let mut options = Self::default();
        for (key, value) in parse_parameter(parameter) {
            options.set(&key, value)?;
        }
        Ok(options)
    }

    fn set(&mut self, key: &str, value: String) -> Result<(), String> {
        match key {
            "dllexport_decl" => self.dllexport_decl = value,
            "speed" => self.enforced_mode = EnforcedMode::Speed,
            "code_size" => self.enforced_mode = EnforcedMode::CodeSize,
            "lite" => self.enforced_mode = EnforcedMode::LiteRuntime,
            "lite_implicit_weak_fields" => {
                self.enforced_mode = EnforcedMode::LiteRuntime;
                self.implicit_weak_fields = true;
                if let Ok(count) = value.trim().parse::<i32>() {
                    self.source_file_count = count.try_into().unwrap_or(0);
                }
            }
            "proto_h" => self.proto_header = true,
            "annotate_accessor" => self.annotate_accessors = true,
            "protos_for_field_listener_events" => {
                self.field_listener_files = value.split(':').map(str::to_string).collect();
            }
            "inject_field_listener_events" => self.inject_field_listener_events = true,
            "forbidden_field_listener_events" => {
                let events = value.split('+').filter(|event| !event.is_empty());
                let forbidden = &mut self.forbidden_field_listener_events;
                forbidden.extend(events.map(str::to_string));
            }
            "experimental_strip_nonfunctional_codegen" => self.strip_nonfunctional_code = true,
            "experimental_cpp_micro_string" => self.use_micro_strings = true,
            "annotate_headers" => self.annotate_headers = true,
            "annotation_pragma_name" => self.annotation_pragma = value,
            "annotation_guard_name" => self.annotation_guard = value,
            "experimental_inline_annotations" => self.inline_annotations = true,
            // These have no effect.
            "descriptor_implicit_weak_messages"
            | "force_eagerly_verified_lazy"
            | "proto_static_reflection_h" => {}
            _ => return Err(format!("Unknown generator option: {key}")),
        }
        Ok(())
    }
}
