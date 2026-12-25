//! What generated code calls the types and default values of fields.

use crate::analyzer::pool::{value_kind, DefaultValue, DescriptorPool, Field, FieldId, ValueKind};
use crate::generator::number_format::{c_escape, simple_dtoa, simple_ftoa};
use crate::languages::objc::names::Names;
use crate::schema::FieldType;

/// Whether values are pointers to objects.
pub fn is_object(field_type: FieldType) -> bool {
    matches!(
        value_kind(field_type),
        ValueKind::String | ValueKind::Message
    )
}

/// The fields for the key and the value if the field is a map.
pub fn map_fields(pool: &DescriptorPool, id: FieldId) -> Option<(FieldId, FieldId)> {
    let entry = pool[id].message_type.filter(|_| pool.is_map(id))?;
    match pool[entry].fields.as_slice() {
        [key, value] => Some((*key, *value)),
        _ => None,
    }
}

/// Name of a type in the names of collection classes.
pub fn fragment(field_type: FieldType) -> &'static str {
    match value_kind(field_type) {
        ValueKind::Int32 => "Int32",
        ValueKind::Uint32 => "UInt32",
        ValueKind::Int64 => "Int64",
        ValueKind::Uint64 => "UInt64",
        ValueKind::Float => "Float",
        ValueKind::Double => "Double",
        ValueKind::Bool => "Bool",
        ValueKind::Enum => "Enum",
        ValueKind::String | ValueKind::Message => "Object",
    }
}

/// Name of a type in the names of `GPBDataType`.
pub fn data_type(field_type: FieldType) -> &'static str {
    match field_type {
        FieldType::Int32 => "Int32",
        FieldType::Uint32 => "UInt32",
        FieldType::Sint32 => "SInt32",
        FieldType::Fixed32 => "Fixed32",
        FieldType::Sfixed32 => "SFixed32",
        FieldType::Int64 => "Int64",
        FieldType::Uint64 => "UInt64",
        FieldType::Sint64 => "SInt64",
        FieldType::Fixed64 => "Fixed64",
        FieldType::Sfixed64 => "SFixed64",
        FieldType::Float => "Float",
        FieldType::Double => "Double",
        FieldType::Bool => "Bool",
        FieldType::String => "String",
        FieldType::Bytes => "Bytes",
        FieldType::Enum => "Enum",
        FieldType::Group => "Group",
        FieldType::Message => "Message",
    }
}

/// The member of the union `GPBGenericValue` for a field.
pub fn generic_value_member(field: &Field) -> &'static str {
    if field.is_repeated() {
        return "valueMessage";
    }
    match field.value_kind() {
        ValueKind::Int32 => "valueInt32",
        ValueKind::Uint32 => "valueUInt32",
        ValueKind::Int64 => "valueInt64",
        ValueKind::Uint64 => "valueUInt64",
        ValueKind::Float => "valueFloat",
        ValueKind::Double => "valueDouble",
        ValueKind::Bool => "valueBool",
        ValueKind::String if field.kind() == FieldType::Bytes => "valueData",
        ValueKind::String => "valueString",
        ValueKind::Enum => "valueEnum",
        ValueKind::Message => "valueMessage",
    }
}

/// Escapes bytes for a string literal. Question marks are escaped too, since
/// they could start a trigraph.
pub fn string_literal(bytes: &[u8]) -> String {
    c_escape(bytes).replace('?', "\\?")
}

fn floating_point(text: String, suffix: &str) -> String {
    match text.as_str() {
        "nan" => "NAN".to_string(),
        "inf" => "INFINITY".to_string(),
        "-inf" => "-INFINITY".to_string(),
        _ if text.contains(['.', 'e']) => text + suffix,
        _ => text,
    }
}

/// The default of a field as an expression.
pub fn default_value(names: &Names, field: &Field) -> String {
    if field.is_repeated() {
        return "nil".to_string();
    }
    match &field.default_value {
        // Compilers read the decimal form of the lowest values as two tokens.
        DefaultValue::Int32(i32::MIN) => "-0x80000000".to_string(),
        DefaultValue::Int32(value) => value.to_string(),
        DefaultValue::Uint32(value) => format!("{value}U"),
        DefaultValue::Int64(i64::MIN) => "-0x8000000000000000LL".to_string(),
        DefaultValue::Int64(value) => format!("{value}LL"),
        DefaultValue::Uint64(value) => format!("{value}ULL"),
        DefaultValue::Double(value) => floating_point(simple_dtoa(*value), ""),
        DefaultValue::Float(value) => floating_point(simple_ftoa(*value), "f"),
        DefaultValue::Bool(true) => "YES".to_string(),
        DefaultValue::Bool(false) => "NO".to_string(),
        DefaultValue::String(value) if value.is_empty() => "nil".to_string(),
        DefaultValue::String(value) if field.kind() == FieldType::Bytes => {
            // The runtime expects a C string that starts with the length.
            let mut bytes = (value.len() as u32).to_be_bytes().to_vec();
            bytes.extend(value);
            format!("(NSData*)\"{}\"", string_literal(&bytes))
        }
        DefaultValue::String(value) => format!("@\"{}\"", string_literal(value)),
        DefaultValue::Enum(value) => names.enum_value(*value),
        DefaultValue::Unset => "nil".to_string(),
    }
}

/// Whether the default of a field is something else than zero or empty.
pub fn has_nonzero_default(pool: &DescriptorPool, field: &Field) -> bool {
    if field.is_repeated() {
        return false;
    }
    match &field.default_value {
        DefaultValue::Int32(value) => *value != 0,
        DefaultValue::Uint32(value) => *value != 0,
        DefaultValue::Int64(value) => *value != 0,
        DefaultValue::Uint64(value) => *value != 0,
        DefaultValue::Double(value) => *value != 0.0,
        DefaultValue::Float(value) => *value != 0.0,
        DefaultValue::Bool(value) => *value,
        DefaultValue::String(value) => !value.is_empty(),
        DefaultValue::Enum(value) => pool[*value].number != 0,
        DefaultValue::Unset => false,
    }
}

/// Combines flags of an enum into one expression.
pub fn flags_expression(enum_name: &str, none: &str, flags: &[&str]) -> String {
    match flags {
        [] => none.to_string(),
        [flag] => (*flag).to_string(),
        _ => format!("({enum_name})({})", flags.join(" | ")),
    }
}
