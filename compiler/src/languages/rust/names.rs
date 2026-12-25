//! Names and paths in the generated code.

use crate::analyzer::pool::{
    DescriptorPool, EnumId, EnumValueId, Field, FieldId, File, FileId, MessageId, Oneof,
};
use crate::generator::strip_proto;
use crate::languages::rust::context::Context;
use crate::languages::rust::keywords::{is_keyword, is_legal_raw_identifier};
use crate::schema::FieldType;

/// The name, changed if it is a keyword.
pub fn safe_name(name: &str) -> String {
    if !is_legal_raw_identifier(name) {
        format!("{name}_")
    } else if is_keyword(name) {
        format!("r#{name}")
    } else {
        name.to_string()
    }
}

pub fn camel_to_snake_case(input: &str) -> String {
    let mut result = String::with_capacity(input.len() + 4);
    let mut previous = None;
    for c in input.chars() {
        if c.is_ascii_uppercase() && previous.is_some_and(|previous| previous != '_') {
            result.push('_');
        }
        result.push(c.to_ascii_lowercase());
        previous = Some(c);
    }
    result
}

/// `foo_bar` to `FooBar`. Capital letters stay.
pub fn snake_to_camel_case(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut capitalize_next = true;
    for c in input.chars() {
        if !c.is_ascii_alphanumeric() {
            capitalize_next = true;
            continue;
        }
        result.push(match capitalize_next {
            true => c.to_ascii_uppercase(),
            false => c,
        });
        capitalize_next = c.is_ascii_digit();
    }
    result
}

/// `FOO_BAR` to `FooBar`.
fn screaming_snake_to_camel_case(input: &str) -> String {
    let mut result = String::with_capacity(input.len());
    let mut capitalize_next = true;
    for c in input.chars() {
        if c.is_ascii_alphabetic() {
            result.push(match capitalize_next {
                true => c.to_ascii_uppercase(),
                false => c.to_ascii_lowercase(),
            });
        } else if c.is_ascii_digit() {
            result.push(c);
        }
        capitalize_next = !c.is_ascii_alphabetic();
    }
    result
}

/// Module of a file, such as `foo_bar_proto` for `foo/bar.proto`.
pub fn file_module_name(file: &File) -> String {
    let mut result = String::with_capacity(file.name.len() + 3);
    if !file.name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        result.push_str("pb_");
    }
    for byte in file.name.bytes() {
        match byte {
            b'/' | b'-' | b'.' | b'_' => result.push('_'),
            _ if byte.is_ascii_alphanumeric() => result.push(char::from(byte)),
            _ => result.push_str(&format!("_{byte:02x}_")),
        }
    }
    safe_name(&result)
}

/// Function that sets up reflection for a file.
pub fn def_init_name(file: &File) -> String {
    format!("{}_def_init", file_module_name(file))
}

/// Variable with the serialized descriptor of a file.
pub fn descriptor_info_name(file: &File) -> String {
    let name = strip_proto(&file.name).replace(['/', '-'], "_");
    format!("{}_DESCRIPTOR_INFO", name.to_ascii_uppercase())
}

/// Whether a type has the name of the view of a message in the same scope.
fn is_view_of_sibling(
    pool: &DescriptorPool,
    name: &str,
    parent: Option<MessageId>,
    file: FileId,
) -> bool {
    let Some(viewed) = name.strip_suffix("View") else {
        return false;
    };
    let siblings = match parent {
        Some(parent) => &pool[parent].nested,
        None => &pool[file].messages,
    };
    siblings.iter().any(|sibling| pool[*sibling].name == viewed)
}

pub fn message_name(pool: &DescriptorPool, id: MessageId) -> String {
    let message = &pool[id];
    let mut name = safe_name(&message.name);
    if is_view_of_sibling(pool, &message.name, message.containing_type, message.file) {
        name.push('_');
    }
    name
}

pub fn enum_name(pool: &DescriptorPool, id: EnumId) -> String {
    let node = &pool[id];
    let mut name = safe_name(&snake_to_camel_case(&node.name));
    if is_view_of_sibling(pool, &node.name, node.containing_type, node.file) {
        name.push('_');
    }
    name
}

pub fn extension_name(extension: &Field) -> String {
    extension.name.to_ascii_uppercase()
}

/// Module with the types that belong to a message.
pub fn message_module_name(name: &str) -> String {
    safe_name(&camel_to_snake_case(name))
}

/// Names the values of an enum. If they start with the name of the enum, in
/// one of several styles, it is left out.
pub struct EnumValueNames {
    prefixes: [String; 3],
}

impl EnumValueNames {
    pub fn new(enum_name: &str) -> Self {
        Self {
            prefixes: [
                enum_name.to_string(),
                screaming_snake_to_camel_case(enum_name),
                camel_to_snake_case(enum_name),
            ],
        }
    }

    fn strip_prefix<'n>(&self, name: &'n str) -> &'n str {
        let has_prefix = |prefix: &&String| {
            let start = name.get(..prefix.len());
            start.is_some_and(|start| start.eq_ignore_ascii_case(prefix))
        };
        let prefix = self.prefixes.iter().find(has_prefix);
        let rest = &name[prefix.map_or(0, String::len)..];
        let rest = match prefix {
            Some(_) => rest.strip_prefix('_').unwrap_or(rest),
            None => rest,
        };
        match rest.is_empty() {
            true => name,
            false => rest,
        }
    }

    pub fn get(&self, value_name: &str) -> String {
        let name = screaming_snake_to_camel_case(self.strip_prefix(value_name));
        match name.starts_with(|c: char| c.is_ascii_digit()) {
            true => format!("_{name}"),
            false => safe_name(&name),
        }
    }
}

pub fn enum_value_name(pool: &DescriptorPool, id: EnumValueId) -> String {
    let value = &pool[id];
    EnumValueNames::new(&pool[value.parent].name).get(&value.name)
}

/// Enum with the values of a oneof.
pub fn oneof_view_name(oneof: &Oneof) -> String {
    format!("{}Oneof", snake_to_camel_case(&oneof.name))
}

/// Enum that says which field of a oneof is set.
pub fn oneof_case_enum_name(oneof: &Oneof) -> String {
    format!("{}Case", snake_to_camel_case(&oneof.name))
}

pub fn oneof_case_name(field: &Field) -> String {
    safe_name(&snake_to_camel_case(&field.name))
}

/// Name of a field for its accessors, with the number added if they could
/// collide with those of another field. It can be a keyword.
pub fn accessor_name(pool: &DescriptorPool, id: FieldId) -> String {
    let field = &pool[id];
    let name = field.name.as_str();
    let has_field = |name: &str| {
        let message = field.containing_type;
        message.is_some_and(|message| pool.find_field_by_name(message, name).is_some())
    };
    let prefixes = ["clear_", "has_", "set_"].into_iter();
    let without_prefixes = prefixes.filter_map(|prefix| name.strip_prefix(prefix));
    let suffixes = ["_mut", "_opt"].into_iter();
    let without_suffixes = suffixes.filter_map(|suffix| name.strip_suffix(suffix));
    if matches!(name, "as" | "as_mut" | "as_view")
        || without_prefixes.chain(without_suffixes).any(has_field)
    {
        return format!("{name}_{}", field.number);
    }
    name.to_string()
}

/// Describes a field in a comment.
pub fn field_comment(pool: &DescriptorPool, field: &Field) -> String {
    let label = if field.is_repeated() {
        "repeated"
    } else {
        "optional"
    };
    let kind = field.kind().value_name()["TYPE_".len()..].to_ascii_lowercase();
    let mut comment = format!("{}: {label} {kind}", field.name);
    let message = field.message_type.map(|id| &pool[id].full_name);
    if let Some(name) = message.or(field.enum_type.map(|id| &pool[id].full_name)) {
        comment.push(' ');
        comment.push_str(name);
    }
    comment
}

/// C function for an operation on a field or oneof.
pub fn thunk_name(full_name: &str, operation: &str) -> String {
    let name = full_name.replace('.', "_");
    format!("proto2_rust_thunk_{name}_{operation}")
}

/// C function for an operation on a message.
pub fn message_thunk_name(full_name: &str, operation: &str) -> String {
    let name = full_name.replace('.', "_");
    format!("proto2_rust_thunk_Message_{name}_{operation}")
}

/// Paths relative to the current module. They end with `::` if they are for
/// modules.
impl Context<'_> {
    fn module_path(&self, parent: Option<MessageId>, file: FileId) -> String {
        let mut modules = Vec::new();
        let mut next = parent;
        while let Some(id) = next {
            modules.push(message_module_name(&self.pool[id].name));
            next = self.pool[id].containing_type;
        }
        modules.push(file_module_name(&self.pool[file]));
        let mut path = match self.is_in_current_crate(file) {
            true => self.root_path(),
            false => self.crate_path(file) + "::",
        };
        for module in modules.iter().rev() {
            path.push_str(module);
            path.push_str("::");
        }
        path
    }

    pub fn module_of_file(&self, file: FileId) -> String {
        self.module_path(None, file)
    }

    pub fn module_of_message(&self, id: MessageId) -> String {
        self.module_path(self.pool[id].containing_type, self.pool[id].file)
    }

    /// The module for the types that belong to a message.
    pub fn module_in_message(&self, id: MessageId) -> String {
        self.module_path(Some(id), self.pool[id].file)
    }

    pub fn message_path(&self, id: MessageId) -> String {
        self.module_of_message(id) + &message_name(self.pool, id)
    }

    pub fn enum_path(&self, id: EnumId) -> String {
        let node = &self.pool[id];
        self.module_path(node.containing_type, node.file) + &enum_name(self.pool, id)
    }

    /// Type of a field, or of its elements.
    pub fn type_path(&self, field: &Field) -> String {
        if let Some(id) = field.message_type {
            return self.message_path(id);
        }
        if let Some(id) = field.enum_type {
            return self.enum_path(id);
        }
        let name = match field.kind() {
            FieldType::Bool => "bool",
            FieldType::Int64 | FieldType::Sint64 | FieldType::Sfixed64 => "i64",
            FieldType::Uint32 | FieldType::Fixed32 => "u32",
            FieldType::Uint64 | FieldType::Fixed64 => "u64",
            FieldType::Float => "f32",
            FieldType::Double => "f64",
            FieldType::Bytes => "::protobuf::ProtoBytes",
            FieldType::String => "::protobuf::ProtoString",
            _ => "i32",
        };
        name.to_string()
    }

    /// The simplest type for views of a field.
    pub fn view_type(&self, field: &Field, lifetime: &str) -> String {
        match field.kind() {
            FieldType::Bytes => format!("&{lifetime} [u8]"),
            FieldType::String => format!("&{lifetime} ::protobuf::ProtoStr"),
            FieldType::Message | FieldType::Group => {
                format!("{}View<{lifetime}>", self.type_path(field))
            }
            _ => self.type_path(field),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_name_of_the_enum_is_left_out_of_its_values() {
        // Arrange
        let names = EnumValueNames::new("FooBar");
        let values = [
            "FOO_BAR_BAZ",
            "FooBarBaz2qux",
            "FOO_BAR",
            "BAR_BAZ",
            "FOO_BAR_2D",
        ];

        // Act
        let names = values.map(|value| names.get(value));

        // Assert
        assert_eq!(names, ["Baz", "Baz2Qux", "FooBar", "BarBaz", "_2D"]);
    }

    #[test]
    fn keywords_become_raw_identifiers_if_possible() {
        // Arrange
        let keywords = ["type", "self", "new", "name"];

        // Act
        let names = keywords.map(safe_name);

        // Assert
        assert_eq!(names, ["r#type", "self_", "new_", "name"]);
    }

    #[test]
    fn words_of_camel_case_names_are_joined_by_underscores() {
        // Arrange
        let inputs = ["FooBar", "fooBAR", "Foo_Bar"];

        // Act
        let names = inputs.map(camel_to_snake_case);

        // Assert
        assert_eq!(names, ["foo_bar", "foo_b_a_r", "foo_bar"]);
    }
}
