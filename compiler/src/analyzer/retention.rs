//! Removes options that are only meant to be seen in source files.

use crate::schema::wire::DescriptorMessage;
use crate::schema::{FieldType, FileDescriptorProto, OptionRetention, SourceCodeInfo};

use crate::analyzer::builtin;
use crate::analyzer::dynamic::{DynamicMessage, Value};
use crate::analyzer::pool::DescriptorPool;

const DESCRIPTOR_FILE: &str = "google/protobuf/descriptor.proto";

/// Removes all options with `retention = RETENTION_SOURCE` from a file, and
/// their source locations.
pub fn strip_source_retention_options(pool: &DescriptorPool, file: &mut FileDescriptorProto) {
    let (pool, message_type) = match pool.find_message(FileDescriptorProto::FULL_NAME) {
        Some(id) => (pool, Some(id)),
        None => {
            let pool = builtin::pool();
            (pool, pool.find_message(FileDescriptorProto::FULL_NAME))
        }
    };
    let message =
        message_type.and_then(|id| DynamicMessage::from_bytes(pool, id, &file.to_bytes()).ok());
    let Some(mut message) = message else {
        return;
    };
    let mut stripped_paths = Vec::new();
    strip_message(pool, &mut message, &mut Vec::new(), &mut stripped_paths);
    if let Ok(stripped) = FileDescriptorProto::from_bytes(&message.to_bytes(pool)) {
        *file = stripped;
    }
    if let Some(info) = &mut file.source_code_info {
        strip_locations(info, &stripped_paths);
    }
}

fn strip_message(
    pool: &DescriptorPool,
    message: &mut DynamicMessage,
    path: &mut Vec<i32>,
    stripped_paths: &mut Vec<Vec<i32>>,
) {
    let mut removed = Vec::new();
    for field in message.present_fields_mut() {
        let node = &pool[field.field];
        path.push(node.number);
        let options = node.settings.options.as_ref();
        if options.is_some_and(|o| o.retention == Some(OptionRetention::Source)) {
            removed.push(node.number);
            stripped_paths.push(path.clone());
        } else if node.kind() == FieldType::Message {
            let is_repeated = node.is_repeated();
            for (i, value) in field.values.iter_mut().enumerate() {
                let Value::Message(child) = value else {
                    continue;
                };
                if is_repeated {
                    path.push(i as i32);
                    strip_message(pool, child, path, stripped_paths);
                    path.pop();
                } else {
                    let was_set = is_options(pool, child) && !is_empty(pool, child);
                    strip_message(pool, child, path, stripped_paths);
                    if was_set && is_empty(pool, child) {
                        removed.push(node.number);
                        stripped_paths.push(path.clone());
                    }
                }
            }
        }
        path.pop();
    }
    for number in removed {
        message.remove(number);
    }
}

fn is_options(pool: &DescriptorPool, message: &DynamicMessage) -> bool {
    let node = &pool[message.message_type];
    pool[node.file].name == DESCRIPTOR_FILE && node.name.ends_with("Options")
}

fn is_empty(pool: &DescriptorPool, message: &DynamicMessage) -> bool {
    message.present_fields(pool).next().is_none() && message.unknown_fields.is_empty()
}

fn strip_locations(info: &mut SourceCodeInfo, stripped_paths: &[Vec<i32>]) {
    if stripped_paths.is_empty() {
        return;
    }
    let is_stripped = |path: &[i32]| stripped_paths.iter().any(|prefix| path.starts_with(prefix));
    info.location
        .retain(|location| !is_stripped(&location.path));
}
