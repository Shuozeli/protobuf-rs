//! Declarations of fields as `.proto` source, for comments.

use crate::analyzer::builtin_pool;
use crate::analyzer::dynamic::{DynamicMessage, Value};
use crate::analyzer::pool::{DefaultValue, DescriptorPool, Element, FieldId, Symbol, ValueKind};
use crate::generator::number_format::{c_escape, simple_dtoa, simple_ftoa};
use crate::schema::{DescriptorMessage, Edition, FieldLabel, FieldOptions, FieldType};

use crate::languages::cpp::context::Context;

fn type_keyword(field_type: FieldType) -> &'static str {
    match field_type {
        FieldType::Double => "double",
        FieldType::Float => "float",
        FieldType::Int64 => "int64",
        FieldType::Uint64 => "uint64",
        FieldType::Int32 => "int32",
        FieldType::Fixed64 => "fixed64",
        FieldType::Fixed32 => "fixed32",
        FieldType::Bool => "bool",
        FieldType::String => "string",
        FieldType::Group => "group",
        FieldType::Message => "message",
        FieldType::Bytes => "bytes",
        FieldType::Uint32 => "uint32",
        FieldType::Enum => "enum",
        FieldType::Sfixed32 => "sfixed32",
        FieldType::Sfixed64 => "sfixed64",
        FieldType::Sint32 => "sint32",
        FieldType::Sint64 => "sint64",
    }
}

/// Text of an option value. `None` for messages, whose text has more lines.
fn value_text(pool: &DescriptorPool, field: FieldId, value: &Value) -> Option<String> {
    Some(match value {
        Value::Int32(v) => v.to_string(),
        Value::Int64(v) => v.to_string(),
        Value::Uint32(v) => v.to_string(),
        Value::Uint64(v) => v.to_string(),
        Value::Double(v) if v.is_nan() => "nan".to_string(),
        Value::Double(v) => simple_dtoa(*v),
        Value::Float(v) if v.is_nan() => "nan".to_string(),
        Value::Float(v) => simple_ftoa(*v),
        Value::Bool(v) => v.to_string(),
        Value::Enum(number) => {
            let enum_type = pool[field].enum_type;
            let known = enum_type.and_then(|id| pool.find_enum_value_by_number(id, *number));
            known.map_or_else(|| number.to_string(), |id| pool[id].name.clone())
        }
        Value::String(bytes) => format!("\"{}\"", c_escape(bytes)),
        Value::Message(_) => return None,
    })
}

/// Appends options as `name = value`, up to the end of the first line.
/// Returns false if there are more lines.
fn append_options(
    pool: &DescriptorPool,
    options: &DynamicMessage,
    parts: &mut Vec<String>,
) -> bool {
    for field in options.present_fields(pool) {
        let node = &pool[field.field];
        let name = if node.is_extension {
            format!("(.{})", node.full_name)
        } else {
            node.name.clone()
        };
        for value in &field.values {
            match value_text(pool, field.field, value) {
                Some(text) => parts.push(format!("{name} = {text}")),
                None => {
                    parts.push(format!("{name} = {{"));
                    return false;
                }
            }
        }
    }
    true
}

impl Context<'_> {
    /// The first line of the declaration of a field, or only its name if the
    /// comments should not change with the options.
    pub fn field_comment(&self, field: FieldId) -> String {
        if self.options.strip_nonfunctional_code {
            self.pool[field].name.clone()
        } else {
            self.field_declaration(field)
        }
    }

    /// Whether the source must have used the group syntax.
    fn is_group_syntax(&self, field: FieldId) -> bool {
        let node = &self.pool[field];
        node.kind() == FieldType::Group && self.pool[node.file].edition.is_legacy()
    }

    fn type_text(&self, field: FieldId) -> String {
        let node = &self.pool[field];
        let message = node.message_type.map(|id| &self.pool[id].full_name);
        let type_name = message.or(node.enum_type.map(|id| &self.pool[id].full_name));
        match type_name {
            Some(name) if !self.is_group_syntax(field) => format!(".{name}"),
            _ => type_keyword(node.kind()).to_string(),
        }
    }

    fn label_text(&self, field: FieldId) -> &'static str {
        let node = &self.pool[field];
        let edition = self.pool[node.file].edition;
        let is_plain = edition == Edition::PROTO3
            && !node.is_required()
            && !node.is_repeated()
            && !node.proto3_optional;
        if self.pool.is_map(field) || self.real_oneof(field).is_some() || is_plain {
            return "";
        }
        match node.label {
            FieldLabel::Repeated => "repeated ",
            _ if !edition.is_legacy() => "",
            FieldLabel::Required => "required ",
            FieldLabel::Optional => "optional ",
        }
    }

    fn default_text(&self, field: FieldId) -> String {
        match &self.pool[field].default_value {
            DefaultValue::Int32(v) => v.to_string(),
            DefaultValue::Int64(v) => v.to_string(),
            DefaultValue::Uint32(v) => v.to_string(),
            DefaultValue::Uint64(v) => v.to_string(),
            DefaultValue::Double(v) => simple_dtoa(*v),
            DefaultValue::Float(v) => simple_ftoa(*v),
            DefaultValue::Bool(v) => v.to_string(),
            DefaultValue::Enum(v) => self.pool[*v].name.clone(),
            DefaultValue::String(v) => format!("\"{}\"", c_escape(v)),
            DefaultValue::Unset => String::new(),
        }
    }

    /// The custom and other options of a field. Returns false if the text
    /// has more than one line.
    fn append_field_options(&self, field: FieldId, parts: &mut Vec<String>) -> bool {
        let own = self.pool.options_bytes(Element::Field(field));
        let bytes = own.map(|(_, bytes)| bytes).unwrap_or_default();
        // Without descriptor.proto there are no custom options.
        let symbol = self.pool.find_symbol(FieldOptions::FULL_NAME);
        let (pool, symbol) = match symbol {
            Some(symbol) => (self.pool, Some(symbol)),
            None => {
                let pool = builtin_pool();
                (pool, pool.find_symbol(FieldOptions::FULL_NAME))
            }
        };
        let Some(Symbol::Message(message)) = symbol else {
            return true;
        };
        let Ok(mut options) = DynamicMessage::from_bytes(pool, message, &bytes) else {
            return true;
        };
        let ctype = pool.find_field_by_name(message, "ctype");
        if let (Some(value), Some(ctype)) = (self.pool[field].legacy_ctype, ctype) {
            options.put(pool, ctype, Value::Enum(value as i32));
        }
        append_options(pool, &options, parts)
    }

    fn field_declaration(&self, field: FieldId) -> String {
        let node = &self.pool[field];
        let entry = node.message_type.filter(|_| self.pool.is_map(field));
        let field_type = match entry {
            Some(entry) => {
                let types = self.pool[entry].fields.iter().map(|id| self.type_text(*id));
                format!("map<{}>", types.collect::<Vec<_>>().join(", "))
            }
            None => self.type_text(field),
        };
        let group = node.message_type.filter(|_| self.is_group_syntax(field));
        let name = group.map_or(&node.name, |id| &self.pool[id].name);
        let label = self.label_text(field);
        let mut text = format!("{label}{field_type} {name} = {}", node.number);

        let mut parts = Vec::new();
        if node.has_default_value {
            parts.push(format!("default = {}", self.default_text(field)));
        }
        if node.has_json_name {
            let json_name = c_escape(node.json_name.as_bytes());
            parts.push(format!("json_name = \"{json_name}\""));
        }
        let is_complete = self.append_field_options(field, &mut parts);
        if !parts.is_empty() {
            text.push_str(&format!(" [{}", parts.join(", ")));
        }
        if !is_complete {
            return text;
        }
        if !parts.is_empty() {
            text.push(']');
        }
        text.push_str(if group.is_some() { " { ... };" } else { ";" });
        text
    }

    /// Whether the value of the field is a number, `bool` or an enum.
    pub fn is_numeric(&self, field: FieldId) -> bool {
        let kind = self.pool[field].value_kind();
        !matches!(kind, ValueKind::String | ValueKind::Message)
    }
}
