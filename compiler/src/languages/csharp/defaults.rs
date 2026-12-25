//! Default values as C# expressions.

use crate::analyzer::pool::{DefaultValue, DescriptorPool, FieldId};
use crate::generator::number_format::format_general;
use crate::generator::to_base64;
use crate::languages::csharp::names::{enum_class_name, enum_value_name};
use crate::schema::FieldType;

/// A `double` or `float` with six digits.
fn floating_point(value: f64, type_name: &str, suffix: &str) -> String {
    if value.is_nan() {
        format!("{type_name}.NaN")
    } else if value.is_infinite() {
        let sign = if value > 0.0 { "Positive" } else { "Negative" };
        format!("{type_name}.{sign}Infinity")
    } else {
        format_general(value, 6) + suffix
    }
}

pub(crate) fn default_value(pool: &DescriptorPool, field: FieldId) -> String {
    let field = &pool[field];
    match &field.default_value {
        DefaultValue::Int32(value) => value.to_string(),
        DefaultValue::Int64(value) => format!("{value}L"),
        DefaultValue::Uint32(value) => value.to_string(),
        DefaultValue::Uint64(value) => format!("{value}UL"),
        DefaultValue::Double(value) => floating_point(*value, "double", "D"),
        DefaultValue::Float(value) => floating_point(f64::from(*value), "float", "F"),
        DefaultValue::Bool(value) => value.to_string(),
        DefaultValue::Enum(value) => {
            let value = &pool[*value];
            let class = enum_class_name(pool, value.parent);
            let name = enum_value_name(&pool[value.parent].name, &value.name);
            format!("{class}.{name}")
        }
        DefaultValue::String(bytes) if field.kind() == FieldType::Bytes => match bytes.as_slice() {
            [] => "pb::ByteString.Empty".to_string(),
            bytes => format!("pb::ByteString.FromBase64(\"{}\")", to_base64(bytes)),
        },
        DefaultValue::String(bytes) => match bytes.as_slice() {
            [] => "\"\"".to_string(),
            bytes => format!(
                "global::System.Text.Encoding.UTF8.GetString(global::System.Convert.\
                 FromBase64String(\"{}\"), 0, {})",
                to_base64(bytes),
                bytes.len()
            ),
        },
        DefaultValue::Unset => "null".to_string(),
    }
}

/// Whether C# fields do not have the default value from the start.
pub(crate) fn needs_initial_value(value: &DefaultValue) -> bool {
    match value {
        DefaultValue::Int32(value) => *value != 0,
        DefaultValue::Int64(value) => *value != 0,
        DefaultValue::Uint32(value) => *value != 0,
        DefaultValue::Uint64(value) => *value != 0,
        DefaultValue::Double(value) => *value != 0.0,
        DefaultValue::Float(value) => *value != 0.0,
        DefaultValue::Bool(value) => *value,
        DefaultValue::Enum(_) | DefaultValue::String(_) | DefaultValue::Unset => true,
    }
}
