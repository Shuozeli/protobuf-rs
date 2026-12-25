//! Names of files, classes and members.

use crate::analyzer::names::PrefixRemover;
use crate::analyzer::pool::{DescriptorPool, EnumId, FieldId, FileId, MessageId, OneofId};
use crate::languages::csharp::Options;

/// Members that every message class has.
const RESERVED_MEMBER_NAMES: [&str; 11] = [
    "Types",
    "Descriptor",
    "Equals",
    "ToString",
    "GetHashCode",
    "WriteTo",
    "Clone",
    "CalculateSize",
    "MergeFrom",
    "OnConstruction",
    "Parser",
];

/// Pascal-cased last part of a file name, such as `FooBar` for
/// `google/protobuf/foo_bar.proto`.
fn file_name_base(pool: &DescriptorPool, file: FileId) -> String {
    let name = &pool[file].name;
    let base = name
        .rsplit_once('/')
        .map_or(name.as_str(), |(_, base)| base);
    pascal_case(base.rsplit_once('.').map_or(base, |(stem, _)| stem))
}

pub(crate) fn file_namespace(pool: &DescriptorPool, file: FileId) -> String {
    let file = &pool[file];
    let options = file.settings.options.as_ref();
    match options.and_then(|options| options.csharp_namespace.as_ref()) {
        Some(namespace) => namespace.clone(),
        None => convert_case(&file.package, true, true),
    }
}

/// A name with `global::` and the namespace of a file.
fn qualified_name(pool: &DescriptorPool, file: FileId, name: &str) -> String {
    let namespace = file_namespace(pool, file);
    let separator = if namespace.is_empty() { "" } else { "." };
    format!("global::{namespace}{separator}{name}")
}

/// Class of a type. Nested types are in a class called `Types`.
fn type_class_name(pool: &DescriptorPool, file: FileId, full_name: &str) -> String {
    let package = &pool[file].package;
    let name = match package.is_empty() {
        true => full_name,
        false => &full_name[package.len() + 1..],
    };
    qualified_name(pool, file, &name.replace('.', ".Types."))
}

pub(crate) fn class_name(pool: &DescriptorPool, message: MessageId) -> String {
    let message = &pool[message];
    type_class_name(pool, message.file, &message.full_name)
}

pub(crate) fn enum_class_name(pool: &DescriptorPool, id: EnumId) -> String {
    let node = &pool[id];
    type_class_name(pool, node.file, &node.full_name)
}

pub(crate) fn unqualified_reflection_class_name(pool: &DescriptorPool, file: FileId) -> String {
    file_name_base(pool, file) + "Reflection"
}

pub(crate) fn reflection_class_name(pool: &DescriptorPool, file: FileId) -> String {
    let name = unqualified_reflection_class_name(pool, file);
    qualified_name(pool, file, &name)
}

pub(crate) fn extension_class_name(pool: &DescriptorPool, file: FileId) -> String {
    file_name_base(pool, file) + "Extensions"
}

/// Where the static member for an extension is.
pub(crate) fn full_extension_name(pool: &DescriptorPool, field: FieldId) -> String {
    let class = match pool[field].extension_scope {
        Some(scope) => class_name(pool, scope) + ".Extensions",
        None => extension_class_name(pool, pool[field].file),
    };
    format!("{class}.{}", property_name(pool, field))
}

/// Path of the generated file.
pub(crate) fn output_file(
    pool: &DescriptorPool,
    file: FileId,
    options: &Options,
) -> Result<String, String> {
    let name = file_name_base(pool, file) + &options.file_extension;
    let mut directory = String::new();
    if let Some(base) = &options.base_namespace {
        let namespace = file_namespace(pool, file);
        let rest = match base.is_empty() {
            true => Some(namespace.as_str()),
            false => namespace
                .strip_prefix(base.as_str())
                .and_then(|rest| match rest.is_empty() {
                    true => Some(rest),
                    false => rest.strip_prefix('.'),
                }),
        };
        let rest = rest.ok_or_else(|| {
            format!("Namespace {namespace} is not a prefix namespace of base namespace {base}")
        })?;
        if !rest.is_empty() {
            directory = rest.replace('.', "/") + "/";
        }
    }
    let path = directory + &name;
    if path.is_empty() {
        return Err("Code generator returned false but provided no error description.".to_string());
    }
    Ok(path)
}

pub(crate) fn pascal_case(input: &str) -> String {
    convert_case(input, true, false)
}

pub(crate) fn camel_case(input: &str) -> String {
    convert_case(input, false, false)
}

fn convert_case(input: &str, starts_upper: bool, keeps_periods: bool) -> String {
    let mut result = String::with_capacity(input.len());
    let mut capitalizes_next = starts_upper;
    for (i, c) in input.chars().enumerate() {
        match c {
            'a'..='z' if capitalizes_next => result.push(c.to_ascii_uppercase()),
            'A'..='Z' if i == 0 && !capitalizes_next => result.push(c.to_ascii_lowercase()),
            '.' if keeps_periods => result.push(c),
            _ if c.is_ascii_alphanumeric() => result.push(c),
            _ => {}
        }
        capitalizes_next = !c.is_ascii_alphabetic();
    }
    if input.ends_with('#') {
        result.push('_');
    }
    // Identifiers cannot start with a digit.
    if input.starts_with('_') && result.starts_with(|c: char| c.is_ascii_digit()) {
        result.insert(0, '_');
    }
    result
}

/// `FOO_BAR` to `FooBar`. Names with other capitalization keep more of it.
fn shouty_to_pascal_case(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut previous = '_';
    for current in input.chars() {
        if current.is_ascii_alphanumeric() {
            result.push(if previous.is_ascii_uppercase() {
                current.to_ascii_lowercase()
            } else if previous.is_ascii_lowercase() {
                current
            } else {
                current.to_ascii_uppercase()
            });
        }
        previous = current;
    }
    result
}

/// `Blue` for the value `COLOR_BLUE` of `Color`.
pub(crate) fn enum_value_name(enum_name: &str, value_name: &str) -> String {
    let stripped = PrefixRemover::new(enum_name).remove(value_name);
    let name = shouty_to_pascal_case(stripped);
    match name.starts_with(|c: char| c.is_ascii_digit()) {
        true => format!("_{name}"),
        false => name,
    }
}

/// Name of a field as in the source. Groups have the name of their type,
/// which has not been changed to lower case.
fn field_name(pool: &DescriptorPool, field: FieldId) -> &str {
    match pool[field].message_type {
        Some(message) if pool.is_group_like(field) => &pool[message].name,
        _ => &pool[field].name,
    }
}

/// Name of a private field, without the underscore at its end.
pub(crate) fn private_name(pool: &DescriptorPool, field: FieldId) -> String {
    camel_case(field_name(pool, field))
}

pub(crate) fn property_name(pool: &DescriptorPool, field: FieldId) -> String {
    let mut name = pascal_case(field_name(pool, field));
    let is_class_name = pool[field]
        .containing_type
        .is_some_and(|message| pool[message].name == name);
    if is_class_name || RESERVED_MEMBER_NAMES.contains(&name.as_str()) {
        name.push('_');
    }
    name
}

/// Name of a field in the enum of a oneof, which also has `None`.
pub(crate) fn oneof_case_name(pool: &DescriptorPool, field: FieldId) -> String {
    let mut name = property_name(pool, field);
    if name == "None" {
        name.push('_');
    }
    name
}

/// The oneof of a field unless it was made for a proto3 `optional` field.
pub(crate) fn real_oneof(pool: &DescriptorPool, field: FieldId) -> Option<OneofId> {
    let oneof = pool[field].containing_oneof;
    oneof.filter(|oneof| !pool.is_synthetic(*oneof))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn enum_values_lose_the_name_of_the_enum() {
        // Arrange
        let values = ["COLOR_BLUE", "COLOR_2", "color", "RED_ish", "DarkRed2x"];

        // Act
        let names = values.map(|value| enum_value_name("Color", value));

        // Assert
        assert_eq!(names, ["Blue", "_2", "Color", "RedIsh", "DarkRed2X"]);
    }

    #[test]
    fn names_never_start_with_a_digit() {
        // Arrange
        let names = ["foo_bar1baz", "__2d", "FooBar", "foo#"];

        // Act
        let converted = names.map(pascal_case);

        // Assert
        assert_eq!(converted, ["FooBar1Baz", "_2D", "FooBar", "Foo_"]);
    }
}
