//! Calls that tell a listener about uses of a message and its fields.

use crate::analyzer::pool::{FieldId, MessageId, ValueKind};

use crate::languages::cpp::context::Context;
use crate::languages::cpp::names::camel_case;
use crate::languages::cpp::variable::{variable, Variable};

const TRACKER: &str = "Impl_::_tracker_";

struct Call {
    /// Name of the event.
    event: &'static str,
    /// Name of the function, with template arguments.
    function: String,
    arguments: Vec<String>,
}

fn call(event: &'static str, function: &str, arguments: Vec<String>) -> Call {
    Call {
        event,
        function: function.to_string(),
        arguments,
    }
}

fn strings(texts: &[&str]) -> Vec<String> {
    texts.iter().map(|text| text.to_string()).collect()
}

/// Expressions for a pointer to the value of a field.
struct Pointers {
    /// The value, or the one at `index` in a repeated field.
    value: String,
    last: String,
    /// The value or the whole repeated field.
    whole: String,
}

impl Default for Pointers {
    fn default() -> Self {
        Self {
            value: "nullptr".to_string(),
            last: "nullptr".to_string(),
            whole: "nullptr".to_string(),
        }
    }
}

impl Context<'_> {
    fn tracker_variables(
        &self,
        message: Option<MessageId>,
        annotation: Option<&str>,
        calls: Vec<Call>,
    ) -> Vec<Variable> {
        let has_tracker = message.is_some_and(|message| self.has_tracker(message));
        let annotation = annotation.filter(|_| self.options.annotate_accessors);
        let to_variable = |call: Call| {
            let forbidden = &self.options.forbidden_field_listener_events;
            let is_tracked =
                has_tracker && !call.function.is_empty() && !forbidden.contains(call.event);
            let mut text = if is_tracked {
                let arguments = call.arguments.join(", ");
                format!("{TRACKER}.{}({arguments});", call.function)
            } else {
                annotation.unwrap_or_default().to_string()
            };
            if !text.is_empty() {
                text.push('\n');
                if has_tracker {
                    let check = "if (::google::protobuf::internal::cpp::IsTrackingEnabled()) ";
                    text.insert_str(0, check);
                }
            }
            variable(format!("annotate_{}", call.event), text).with_suffix(";")
        };
        calls.into_iter().map(to_variable).collect()
    }

    /// Variables with calls for the methods of a message.
    pub fn message_tracker_calls(&self, message: MessageId) -> Vec<Variable> {
        let extensions = if self.pool.is_map_entry(message) {
            "_extensions_"
        } else {
            "_impl_._extensions_"
        };
        let extension = |event: &'static str, function: &str, pointer: String| {
            let pointer = format!("_proto_TypeTraits::{pointer}");
            let arguments = vec!["this".to_string(), "id.number()".to_string(), pointer];
            call(event, function, arguments)
        };
        let singular = |event, function: &str| {
            let get = format!("GetPtr(id.number(), {extensions}, id.default_value_ref())");
            extension(event, function, get)
        };
        let at_index = |event, function: &str| {
            let get = format!("GetPtr(id.number(), {extensions}, index)");
            extension(event, function, get)
        };
        let added = |event, function: &str| {
            let size = format!("{extensions}.ExtensionSize(id.number())");
            let get = format!("GetPtr(id.number(), {extensions}, {size} - 1)");
            extension(event, function, get)
        };
        let list = |event, function: &str| {
            let get = format!("GetRepeatedPtr(id.number(), {extensions})");
            extension(event, function, get)
        };
        let calls = vec![
            call("serialize", "OnSerialize", strings(&["&this_"])),
            call("deserialize", "OnDeserialize", strings(&["&this_"])),
            call("reflection", "OnGetMetadata", Vec::new()),
            call("bytesize", "OnByteSize", strings(&["&this_"])),
            call("mergefrom", "OnMergeFrom", strings(&["&this_", "&from"])),
            call("unknown_fields", "OnUnknownFields", strings(&["this"])),
            call(
                "mutable_unknown_fields",
                "OnMutableUnknownFields",
                strings(&["this"]),
            ),
            singular("extension_has", "OnHasExtension"),
            singular("extension_get", "OnGetExtension"),
            singular("extension_mutable", "OnMutableExtension"),
            singular("extension_set", "OnSetExtension"),
            singular("extension_release", "OnReleaseExtension"),
            at_index("repeated_extension_get", "OnGetExtension"),
            at_index("repeated_extension_mutable", "OnMutableExtension"),
            at_index("repeated_extension_set", "OnSetExtension"),
            added("repeated_extension_add", "OnAddExtension"),
            added("repeated_extension_add_mutable", "OnAddMutableExtension"),
            list("extension_repeated_size", "OnExtensionSize"),
            list("repeated_extension_list", "OnListExtension"),
            list("repeated_extension_list_mutable", "OnMutableListExtension"),
            // Not reported, but the templates have a place for it.
            call("extension_clear", "", Vec::new()),
        ];
        self.tracker_variables(Some(message), None, calls)
    }

    fn repeated_pointers(&self, field: FieldId) -> Pointers {
        if self.pool[field].value_kind() == ValueKind::Message {
            return Pointers::default();
        }
        let accessor = format!("_internal_{}()", self.field_name(field));
        Pointers {
            value: format!("&{accessor}.Get(index)"),
            last: format!("&{accessor}.Get({accessor}.size() - 1)"),
            whole: format!("&{accessor}"),
        }
    }

    fn string_pointer(&self, field: FieldId) -> String {
        let member = self.field_member(field);
        let is_arena_string = self.is_arena_string(field);
        let default = format!("Impl_::{}", self.default_constant(field));
        let has_default = !self.default_string(field).is_empty();
        let Some(oneof) = self.real_oneof(field) else {
            return if is_arena_string && has_default {
                format!("{member}.IsDefault() ? &{default}.get() : {member}.UnsafeGetPointer()")
            } else {
                format!("&{member}")
            };
        };
        let is_micro_string = self.is_micro_string(field);
        let pointer = if is_arena_string {
            format!("{member}.UnsafeGetPointer()")
        } else if is_micro_string {
            format!("&{member}")
        } else {
            member
        };
        let oneof = &self.pool[oneof].name;
        let case = camel_case(&self.pool[field].name, true);
        let otherwise = match (has_default && !is_micro_string, is_arena_string) {
            (false, _) => "nullptr".to_string(),
            (true, false) => format!("&{default}"),
            (true, true) => format!("&{default}.get()"),
        };
        format!("{oneof}_case() == k{case} ? {pointer} : {otherwise}")
    }

    fn singular_pointers(&self, field: FieldId) -> Pointers {
        let node = &self.pool[field];
        let options = node.settings.options.as_ref();
        let is_lazy =
            options.is_some_and(|o| o.lazy == Some(true) || o.unverified_lazy == Some(true));
        let mut pointers = Pointers::default();
        match node.value_kind() {
            ValueKind::Message => {
                if is_lazy {
                    pointers.value = format!("&{}", self.field_member(field));
                }
            }
            ValueKind::String => {
                pointers.value = self.string_pointer(field);
                pointers.whole = pointers.value.clone();
            }
            _ => {
                pointers.value = format!("&{}", self.field_member(field));
                pointers.whole = pointers.value.clone();
            }
        }
        pointers
    }

    /// Variables with calls for the accessors of a field.
    pub fn field_tracker_calls(&self, field: FieldId) -> Vec<Variable> {
        let node = &self.pool[field];
        let pointers = if node.is_repeated() {
            self.repeated_pointers(field)
        } else {
            self.singular_pointers(field)
        };
        let Pointers { value, last, whole } = &pointers;
        let calls = [
            ("get", "OnGet", value),
            ("set", "OnSet", value),
            ("has", "OnHas", value),
            ("mutable", "OnMutable", value),
            ("release", "OnRelease", value),
            ("clear", "OnClear", whole),
            ("size", "OnSize", whole),
            ("list", "OnList", whole),
            ("mutable_list", "OnMutableList", whole),
            ("add", "OnAdd", last),
            ("add_mutable", "OnAddMutable", last),
        ];
        let calls = calls.into_iter().map(|(event, function, pointer)| {
            let function = format!("{function}<{}>", node.index);
            call(event, &function, vec!["this".to_string(), pointer.clone()])
        });
        let annotation = format!("{}_AccessedNoStrip = true;", self.field_name(field));
        self.tracker_variables(node.containing_type, Some(&annotation), calls.collect())
    }
}
