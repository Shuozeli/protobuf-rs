//! The option `(pb.enumvalue.json)`, which sets the name of an enum value in
//! JSON.

use protoc_rs_analyzer::builtin_pool;
use protoc_rs_analyzer::dynamic::{DynamicMessage, Value};
use protoc_rs_analyzer::pool::{DescriptorPool, Element, EnumId, EnumValueId, FileId, MessageId};

const EXTENSION: &str = "pb.enumvalue.json";
const FIELD: &str = "string";

/// The name of an enum value in JSON if it has the option.
pub(crate) fn custom_json_name(pool: &DescriptorPool, id: EnumValueId) -> Option<Vec<u8>> {
    let (type_name, bytes) = pool.options_bytes(Element::EnumValue(id))?;
    let pool = builtin_pool();
    let options = DynamicMessage::from_bytes(pool, pool.find_message(type_name)?, &bytes).ok()?;
    let extension = options.get(pool, pool.find_extension(EXTENSION)?)?;
    let Value::Message(json) = extension else {
        return None;
    };
    let field = pool.find_field_by_name(json.message_type, FIELD)?;
    match json.get(pool, field) {
        Some(Value::String(name)) => Some(name.clone()),
        _ => Some(Vec::new()),
    }
}

/// Full names of the enum values of a file that have the option, with their
/// name in JSON.
pub(crate) fn custom_json_names(pool: &DescriptorPool, file: FileId) -> Vec<(String, Vec<u8>)> {
    let mut names = Vec::new();
    for id in &pool[file].enums {
        add_enum(pool, *id, &mut names);
    }
    for id in &pool[file].messages {
        add_message(pool, *id, &mut names);
    }
    names
}

fn add_enum(pool: &DescriptorPool, id: EnumId, names: &mut Vec<(String, Vec<u8>)>) {
    let node = &pool[id];
    for value in &node.values {
        if let Some(name) = custom_json_name(pool, *value) {
            names.push((format!("{}.{}", node.full_name, pool[*value].name), name));
        }
    }
}

fn add_message(pool: &DescriptorPool, id: MessageId, names: &mut Vec<(String, Vec<u8>)>) {
    for id in &pool[id].enums {
        add_enum(pool, *id, names);
    }
    for id in &pool[id].nested {
        add_message(pool, *id, names);
    }
}
