//! The first line of fields and enum values as the C++ library prints them.
//! It is part of the documentation comments.

use protoc_rs_analyzer::dynamic::DynamicMessage;
use protoc_rs_analyzer::pool::{
    DefaultValue, DescriptorPool, Element, EnumValueId, Field, FieldId,
};
use protoc_rs_analyzer::{builtin_pool, text_format};
use protoc_rs_generator::number_format::{c_escape, simple_dtoa, simple_ftoa};
use protoc_rs_schema::{
    DescriptorMessage, Edition, EnumValueOptions, FieldLabel, FieldOptions, UnknownFieldSet,
};

fn type_name(pool: &DescriptorPool, field: &Field) -> String {
    let message = field.message_type.map(|id| &pool[id].full_name);
    let name = message.or(field.enum_type.map(|id| &pool[id].full_name));
    match name {
        Some(name) => format!(".{name}"),
        None => field.kind().proto_name().to_string(),
    }
}

fn field_type_name(pool: &DescriptorPool, id: FieldId) -> String {
    let entry = pool[id].message_type.filter(|_| pool.is_map(id));
    match entry.map(|entry| pool[entry].fields.as_slice()) {
        Some([key, value]) => {
            let (key, value) = (&pool[*key], &pool[*value]);
            format!("map<{}, {}>", type_name(pool, key), type_name(pool, value))
        }
        _ => type_name(pool, &pool[id]),
    }
}

/// The label with a space, unless it is implied.
fn label(pool: &DescriptorPool, id: FieldId) -> &'static str {
    let field = &pool[id];
    let edition = pool[field.file].edition;
    let is_legacy = matches!(edition, Edition::PROTO2 | Edition::PROTO3);
    let oneof = field.containing_oneof;
    if pool.is_map(id) || oneof.is_some_and(|oneof| !pool.is_synthetic(oneof)) {
        return "";
    }
    match field.label {
        FieldLabel::Repeated => "repeated ",
        FieldLabel::Required if is_legacy => "required ",
        FieldLabel::Optional if edition == Edition::PROTO2 || field.proto3_optional => "optional ",
        _ => "",
    }
}

fn default_value(pool: &DescriptorPool, value: &DefaultValue) -> String {
    match value {
        DefaultValue::Int32(value) => value.to_string(),
        DefaultValue::Int64(value) => value.to_string(),
        DefaultValue::Uint32(value) => value.to_string(),
        DefaultValue::Uint64(value) => value.to_string(),
        DefaultValue::Double(value) if value.is_nan() => "nan".to_string(),
        DefaultValue::Double(value) => simple_dtoa(*value),
        DefaultValue::Float(value) if value.is_nan() => "nan".to_string(),
        DefaultValue::Float(value) => simple_ftoa(*value),
        DefaultValue::Bool(value) => value.to_string(),
        DefaultValue::Enum(value) => pool[*value].name.clone(),
        DefaultValue::String(bytes) => format!("\"{}\"", c_escape(bytes)),
        DefaultValue::Unset => String::new(),
    }
}

/// The options that are on the first line, and whether that is all of them.
/// The line ends after the start of the first message.
fn options(pool: &DescriptorPool, type_name: &str, bytes: &[u8]) -> (Vec<String>, bool) {
    let (pool, message_type) = match pool.find_message(type_name) {
        Some(id) => (pool, Some(id)),
        None => (builtin_pool(), builtin_pool().find_message(type_name)),
    };
    let message = message_type.and_then(|id| DynamicMessage::from_bytes(pool, id, bytes).ok());
    let Some(mut message) = message else {
        return (Vec::new(), true);
    };
    message.unknown_fields = UnknownFieldSet::default();
    let mut options = Vec::new();
    for line in text_format::print(pool, &message).lines() {
        let (name, value) = match line.strip_suffix(" {") {
            Some(name) => (name, "{"),
            None => line.split_once(": ").unwrap_or((line, "")),
        };
        let extension = name.strip_prefix('[').and_then(|n| n.strip_suffix(']'));
        options.push(match extension {
            Some(extension) => format!("(.{extension}) = {value}"),
            None => format!("{name} = {value}"),
        });
        if value == "{" {
            return (options, false);
        }
    }
    (options, true)
}

/// The options of a field in binary format.
fn field_options(pool: &DescriptorPool, id: FieldId) -> Vec<u8> {
    let mut bytes = pool.options_bytes(Element::Field(id)).unwrap_or_default().1;
    // Descriptors have the string type of C++ as a feature instead.
    if pool[id].legacy_ctype.is_some() {
        let options = FieldOptions {
            ctype: pool[id].legacy_ctype,
            ..Default::default()
        };
        bytes.extend(options.to_bytes());
    }
    bytes
}

/// Adds the options in brackets.
fn finish_line(mut line: String, options: Vec<String>, is_complete: bool) -> String {
    if !options.is_empty() {
        line += &format!(" [{}", options.join(", "));
        if !is_complete {
            return line;
        }
        line.push(']');
    }
    line + ";"
}

pub(crate) fn field_line(pool: &DescriptorPool, id: FieldId) -> String {
    let field = &pool[id];
    let mut entries = Vec::new();
    if field.has_default_value {
        entries.push(format!(
            "default = {}",
            default_value(pool, &field.default_value)
        ));
    }
    if field.has_json_name {
        entries.push(format!(
            "json_name = \"{}\"",
            c_escape(field.json_name.as_bytes())
        ));
    }
    let (options, is_complete) = options(pool, FieldOptions::FULL_NAME, &field_options(pool, id));
    entries.extend(options);
    let type_name = field_type_name(pool, id);
    let line = format!(
        "{}{type_name} {} = {}",
        label(pool, id),
        field.name,
        field.number
    );
    finish_line(line, entries, is_complete)
}

pub(crate) fn enum_value_line(pool: &DescriptorPool, id: EnumValueId) -> String {
    let value = &pool[id];
    let bytes = pool
        .options_bytes(Element::EnumValue(id))
        .unwrap_or_default()
        .1;
    let (options, is_complete) = options(pool, EnumValueOptions::FULL_NAME, &bytes);
    finish_line(
        format!("{} = {}", value.name, value.number),
        options,
        is_complete,
    )
}
