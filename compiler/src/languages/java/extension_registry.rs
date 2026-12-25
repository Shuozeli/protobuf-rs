//! Finds the extensions that a file uses in its options.

use crate::analyzer::dynamic::{DynamicMessage, Value};
use crate::analyzer::pool::{DescriptorPool, FieldId, FileId};
use std::collections::{BTreeMap, HashSet};

use crate::languages::java::context::Context;
use crate::languages::java::shared_code::descriptor_bytes;

/// Extensions in the order of their full names.
#[derive(Default)]
pub struct UsedExtensions {
    pub required: Vec<FieldId>,
    /// Those from files that are only imported for options. They may be
    /// missing when the program runs.
    pub optional: Vec<FieldId>,
}

impl UsedExtensions {
    pub fn is_empty(&self) -> bool {
        self.required.is_empty() && self.optional.is_empty()
    }
}

/// Stops at the first field that is not known. Returns false in this case.
fn collect<'p>(
    pool: &'p DescriptorPool,
    message: &DynamicMessage,
    found: &mut BTreeMap<&'p str, FieldId>,
) -> bool {
    if !message.unknown_fields.fields.is_empty() {
        return false;
    }
    message.present_fields(pool).all(|field| {
        let node = &pool[field.field];
        if node.is_extension {
            found.insert(&node.full_name, field.field);
        }
        field.values.iter().all(|value| match value {
            Value::Message(message) => collect(pool, message, found),
            _ => true,
        })
    })
}

fn add_public_dependencies(pool: &DescriptorPool, file: FileId, files: &mut HashSet<FileId>) {
    if !files.insert(file) {
        return;
    }
    let node = &pool[file];
    for index in &node.public_dependencies {
        let index = usize::try_from(*index).ok();
        if let Some(dependency) = index.and_then(|index| node.dependencies.get(index)) {
            add_public_dependencies(pool, *dependency, files);
        }
    }
}

/// The extensions in the options of the file and its elements.
pub fn used_extensions(cx: &Context) -> UsedExtensions {
    let pool = cx.pool;
    // Without this type no file can extend the options.
    let Some(file_type) = pool.find_message("google.protobuf.FileDescriptorProto") else {
        return UsedExtensions::default();
    };
    let bytes = descriptor_bytes(pool, cx.file);
    let Ok(message) = DynamicMessage::from_bytes(pool, file_type, &bytes) else {
        return UsedExtensions::default();
    };
    let mut found = BTreeMap::new();
    collect(pool, &message, &mut found);
    if cx.options.strip_nonfunctional_codegen {
        found.retain(|_, id| {
            let extended = pool[*id].containing_type;
            extended.is_none_or(|id| pool[id].full_name != "google.protobuf.FeatureSet")
        });
    }
    let mut files = HashSet::from([cx.file]);
    for dependency in &pool[cx.file].dependencies {
        add_public_dependencies(pool, *dependency, &mut files);
    }
    let (required, optional) = found
        .into_values()
        .partition(|id| files.contains(&pool[*id].file));
    UsedExtensions { required, optional }
}
