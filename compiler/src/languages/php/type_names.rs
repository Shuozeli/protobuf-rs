//! Types of fields in PHP signatures and documentation comments.

use crate::analyzer::pool::{Field, FieldId, ValueKind};
use crate::languages::php::names::message_class_name;
use crate::languages::php::Context;

const MAP: &str = "\\Google\\Protobuf\\Internal\\MapField";

/// Type of one value. 64-bit integers can be strings on some platforms.
fn value_type(context: Context, field: &Field) -> String {
    let name = match field.value_kind() {
        ValueKind::Int32 | ValueKind::Uint32 | ValueKind::Enum => "int",
        ValueKind::Int64 | ValueKind::Uint64 => "int|string",
        ValueKind::Double | ValueKind::Float => "float",
        ValueKind::Bool => "bool",
        ValueKind::String => "string",
        ValueKind::Message => {
            let class = field.message_type.map(|id| message_class_name(context, id));
            return format!("\\{}", class.unwrap_or_default());
        }
    };
    name.to_string()
}

/// Type of the parameter of a setter.
pub(crate) fn setter_type(context: Context, id: FieldId) -> String {
    let field = &context.pool[id];
    if context.pool.is_map(id) {
        format!("array|{MAP}")
    } else if field.is_repeated() {
        "array|RepeatedField".to_string()
    } else if field.message_type.is_some() {
        value_type(context, field) + "|null"
    } else {
        value_type(context, field)
    }
}

/// Type of the parameter of a setter in its documentation.
pub(crate) fn documented_setter_type(context: Context, id: FieldId) -> String {
    let field = &context.pool[id];
    if context.pool.is_map(id) {
        return format!("array|{MAP}");
    }
    let name = value_type(context, field);
    match field.is_repeated() {
        true => name.replace('|', "[]|") + "[]",
        false => name,
    }
}

/// Type of the result of a getter in its documentation.
pub(crate) fn documented_getter_type(context: Context, id: FieldId) -> String {
    let field = &context.pool[id];
    if context.pool.is_map(id) {
        return MAP.to_string();
    }
    let name = value_type(context, field);
    match field.is_repeated() {
        true => format!("RepeatedField<{}>", name.replace('|', ">|RepeatedField<")),
        false => name,
    }
}
