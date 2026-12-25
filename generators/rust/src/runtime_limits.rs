//! Checks that the upb runtime can load the descriptors of a file. It is
//! stricter than the compiler.

use protoc_rs_analyzer::pool::{DescriptorPool, FileId, MessageId};
use protoc_rs_schema::JsonFormat;
use std::collections::HashSet;

/// Required fields that a message can have.
const MAX_REQUIRED_FIELDS: usize = 63;

/// Checks messages of a file and everything it imports.
pub fn check(pool: &DescriptorPool, file: FileId) -> Result<(), String> {
    let mut visited = HashSet::new();
    let mut queue = vec![file];
    while let Some(id) = queue.pop() {
        if !visited.insert(id) {
            continue;
        }
        let file = &pool[id];
        for message in &file.messages {
            check_message(pool, *message).map_err(|error| {
                format!("Cannot load the descriptors of {}: {error}", file.name)
            })?;
        }
        queue.extend(&file.dependencies);
    }
    Ok(())
}

fn check_message(pool: &DescriptorPool, id: MessageId) -> Result<(), String> {
    let message = &pool[id];
    for nested in &message.nested {
        check_message(pool, *nested)?;
    }
    let fields = message.fields.iter().map(|id| &pool[*id]);
    if fields.clone().filter(|field| field.is_required()).count() > MAX_REQUIRED_FIELDS {
        return Err(format!("Too many required fields in {}", message.full_name));
    }
    let options = message.settings.options.as_ref();
    if options.is_some_and(|o| o.deprecated_legacy_json_field_conflicts == Some(true)) {
        return Ok(());
    }
    let supports_json = message.settings.features.json_format == Some(JsonFormat::Allow);
    let oneofs = message.oneofs.iter().map(|id| pool[*id].name.as_str());
    let mut names: HashSet<&str> = oneofs.collect();
    let mut json_names = HashSet::new();
    for field in fields {
        let json_name = field.json_name.as_str();
        names.insert(&field.name);
        if supports_json && field.name != json_name && names.contains(json_name) {
            return Err(format!(
                "duplicate json_name for ({}) with original field name ({json_name})",
                field.name
            ));
        }
        if !json_names.insert(json_name) {
            return Err(format!("duplicate json_name ({json_name})"));
        }
    }
    Ok(())
}
