use crate::parser::number_format::{c_escape, simple_dtoa, simple_ftoa};
use crate::schema::{UnknownFieldSet, UnknownValue};

use crate::analyzer::dynamic::{map_key, DynamicMessage, Value};
use crate::analyzer::pool::*;

/// How deep to look for messages in unknown length-delimited fields.
const UNKNOWN_FIELD_DEPTH: usize = 10;

pub fn print(pool: &DescriptorPool, message: &DynamicMessage) -> String {
    let mut out = String::new();
    print_message(pool, message, 0, &mut out);
    out
}

pub fn print_unknown_fields(fields: &UnknownFieldSet) -> String {
    let mut out = String::new();
    print_unknown(fields, 0, UNKNOWN_FIELD_DEPTH, &mut out);
    out
}

fn print_message(pool: &DescriptorPool, message: &DynamicMessage, depth: usize, out: &mut String) {
    if pool.is_map_entry(message.message_type) {
        for id in &pool[message.message_type].fields {
            print_field(pool, *id, &message.map_entry_value(pool, *id), depth, out);
        }
    } else {
        for field in message.present_fields(pool) {
            let mut values: Vec<&Value> = field.values.iter().collect();
            if pool.is_map(field.field) {
                values.sort_by_cached_key(|value| map_key(pool, value));
            }
            for value in values {
                print_field(pool, field.field, value, depth, out);
            }
        }
    }
    print_unknown(&message.unknown_fields, depth, UNKNOWN_FIELD_DEPTH, out);
}

fn indent(depth: usize, out: &mut String) {
    for _ in 0..depth {
        out.push_str("  ");
    }
}

fn field_name(pool: &DescriptorPool, id: FieldId) -> String {
    let field = &pool[id];
    match (field.message_type, field.containing_type) {
        (Some(message), Some(parent))
            if field.is_extension
                && pool.is_message_set(parent)
                && !field.is_repeated()
                && field.extension_scope == Some(message) =>
        {
            format!("[{}]", pool[message].full_name)
        }
        _ if field.is_extension => format!("[{}]", field.full_name),
        (Some(message), _) if pool.is_group_like(id) => pool[message].name.clone(),
        _ => field.name.clone(),
    }
}

fn print_field(pool: &DescriptorPool, id: FieldId, value: &Value, depth: usize, out: &mut String) {
    indent(depth, out);
    out.push_str(&field_name(pool, id));
    let text = match value {
        Value::Message(message) => {
            out.push_str(" {\n");
            print_message(pool, message, depth + 1, out);
            indent(depth, out);
            out.push_str("}\n");
            return;
        }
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
            let enum_type = pool[id].enum_type;
            let known = enum_type.and_then(|e| pool.find_enum_value_by_number(e, *number));
            known.map_or_else(|| number.to_string(), |v| pool[v].name.clone())
        }
        Value::String(bytes) => format!("\"{}\"", c_escape(bytes)),
    };
    out.push_str(": ");
    out.push_str(&text);
    out.push('\n');
}

fn print_unknown(fields: &UnknownFieldSet, depth: usize, budget: usize, out: &mut String) {
    for field in &fields.fields {
        indent(depth, out);
        out.push_str(&field.number.to_string());
        let text = match &field.value {
            UnknownValue::Varint(v) => v.to_string(),
            UnknownValue::Fixed32(v) => format!("0x{v:08x}"),
            UnknownValue::Fixed64(v) => format!("0x{v:016x}"),
            UnknownValue::LengthDelimited(bytes) => {
                let nested = Some(bytes)
                    .filter(|bytes| !bytes.is_empty() && budget > 0)
                    .and_then(|bytes| UnknownFieldSet::from_bytes(bytes).ok());
                if let Some(nested) = nested {
                    print_unknown_message(&nested, depth, budget - 1, out);
                    continue;
                }
                format!("\"{}\"", c_escape(bytes))
            }
            UnknownValue::Group(group) => {
                print_unknown_message(group, depth, budget.saturating_sub(1), out);
                continue;
            }
        };
        out.push_str(": ");
        out.push_str(&text);
        out.push('\n');
    }
}

fn print_unknown_message(fields: &UnknownFieldSet, depth: usize, budget: usize, out: &mut String) {
    out.push_str(" {\n");
    print_unknown(fields, depth + 1, budget, out);
    indent(depth, out);
    out.push_str("}\n");
}
