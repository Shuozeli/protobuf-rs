//! Default values of fields as Java expressions.

use crate::analyzer::pool::{DefaultValue, DescriptorPool, EnumValueId, Field, FieldId};
use crate::generator::number_format::{c_escape, simple_dtoa, simple_ftoa};
use crate::schema::FieldType;

use crate::languages::java::class_names::ClassNames;

fn double_text(value: f64) -> String {
    match value {
        f64::INFINITY => "Double.POSITIVE_INFINITY".to_string(),
        f64::NEG_INFINITY => "Double.NEGATIVE_INFINITY".to_string(),
        _ if value.is_nan() => "Double.NaN".to_string(),
        _ => simple_dtoa(value) + "D",
    }
}

fn float_text(value: f32) -> String {
    match value {
        f32::INFINITY => "Float.POSITIVE_INFINITY".to_string(),
        f32::NEG_INFINITY => "Float.NEGATIVE_INFINITY".to_string(),
        _ if value.is_nan() => "Float.NaN".to_string(),
        _ => simple_ftoa(value) + "F",
    }
}

fn string_text(field: &Field, bytes: &[u8]) -> String {
    let escaped = c_escape(bytes);
    if field.kind() == FieldType::String {
        if bytes.is_ascii() {
            return format!("\"{escaped}\"");
        }
        return format!("com.google.protobuf.Internal.stringDefaultValue(\"{escaped}\")");
    }
    if field.has_default_value {
        return format!("com.google.protobuf.Internal.bytesDefaultValue(\"{escaped}\")");
    }
    "com.google.protobuf.ByteString.EMPTY".to_string()
}

/// The default of an enum field, which is the first value unless the source
/// says otherwise.
pub fn default_enum_value(pool: &DescriptorPool, field: &Field) -> Option<EnumValueId> {
    match field.default_value {
        DefaultValue::Enum(id) => Some(id),
        _ => pool[field.enum_type?].values.first().copied(),
    }
}

/// The default value of a field in Java.
pub fn default_value(pool: &DescriptorPool, classes: &ClassNames, id: FieldId) -> String {
    let field = &pool[id];
    if let Some(message) = field.message_type {
        return classes.message(message) + ".getDefaultInstance()";
    }
    if let Some(value) = default_enum_value(pool, field) {
        let value = &pool[value];
        return format!("{}.{}", classes.enumeration(value.parent), value.name);
    }
    match &field.default_value {
        DefaultValue::Int32(v) => v.to_string(),
        // Java has no unsigned numbers.
        DefaultValue::Uint32(v) => (*v as i32).to_string(),
        DefaultValue::Int64(v) => format!("{v}L"),
        DefaultValue::Uint64(v) => format!("{}L", *v as i64),
        DefaultValue::Double(v) => double_text(*v),
        DefaultValue::Float(v) => float_text(*v),
        DefaultValue::Bool(v) => v.to_string(),
        DefaultValue::String(bytes) => string_text(field, bytes),
        DefaultValue::Enum(_) | DefaultValue::Unset => String::new(),
    }
}

/// Whether Java initializes a variable to that value anyway.
pub fn is_java_default(pool: &DescriptorPool, id: FieldId) -> bool {
    let field = &pool[id];
    if let Some(value) = default_enum_value(pool, field) {
        return pool[value].number == 0;
    }
    match &field.default_value {
        DefaultValue::Int32(v) => *v == 0,
        DefaultValue::Int64(v) => *v == 0,
        DefaultValue::Uint32(v) => *v == 0,
        DefaultValue::Uint64(v) => *v == 0,
        DefaultValue::Double(v) => *v == 0.0,
        DefaultValue::Float(v) => *v == 0.0,
        DefaultValue::Bool(v) => !*v,
        DefaultValue::Enum(_) | DefaultValue::String(_) | DefaultValue::Unset => false,
    }
}
