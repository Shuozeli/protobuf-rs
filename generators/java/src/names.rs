//! Rules for names in Java and Kotlin that do not depend on the file.

use protoc_rs_analyzer::names::to_camel_case;
use protoc_rs_analyzer::pool::{DescriptorPool, FieldId};

const RESERVED_NAMES: [&str; 54] = [
    "abstract",
    "assert",
    "boolean",
    "break",
    "byte",
    "case",
    "catch",
    "char",
    "class",
    "const",
    "continue",
    "default",
    "do",
    "double",
    "else",
    "enum",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "for",
    "goto",
    "if",
    "implements",
    "import",
    "instanceof",
    "int",
    "interface",
    "java",
    "long",
    "native",
    "new",
    "null",
    "package",
    "private",
    "protected",
    "public",
    "return",
    "short",
    "static",
    "strictfp",
    "super",
    "switch",
    "synchronized",
    "this",
    "throw",
    "throws",
    "transient",
    "true",
    "try",
    "void",
    "volatile",
    "while",
];

/// Names in upper camel case whose accessors would collide with methods of
/// the base classes.
const FORBIDDEN_FIELD_NAMES: [&str; 9] = [
    "Class",
    "DefaultInstanceForType",
    "ParserForType",
    "SerializedSize",
    "AllFields",
    "DescriptorForType",
    "InitializationErrorString",
    "UnknownFields",
    "CachedSize",
];

const KOTLIN_KEYWORDS: [&str; 31] = [
    "as",
    "as?",
    "break",
    "class",
    "continue",
    "do",
    "else",
    "false",
    "for",
    "fun",
    "if",
    "in",
    "!in",
    "interface",
    "is",
    "!is",
    "null",
    "object",
    "package",
    "return",
    "super",
    "this",
    "throw",
    "true",
    "try",
    "typealias",
    "typeof",
    "val",
    "var",
    "when",
    "while",
];

/// Turns `foo_bar` into `fooBar` or `FooBar`. A `#` at the end becomes `_`.
pub fn underscores_to_camel_case(input: &str, capitalize_first: bool) -> String {
    let mut capitalize_next = capitalize_first;
    let mut result = String::with_capacity(input.len());
    for (i, c) in input.chars().enumerate() {
        match c {
            'a'..='z' if capitalize_next => result.push(c.to_ascii_uppercase()),
            'a'..='z' => result.push(c),
            'A'..='Z' if i == 0 && !capitalize_next => result.push(c.to_ascii_lowercase()),
            'A'..='Z' | '0'..='9' => result.push(c),
            _ => {}
        }
        capitalize_next = !c.is_ascii_alphabetic();
    }
    if input.ends_with('#') {
        result.push('_');
    }
    result
}

/// Name of a field before the conversion to camel case.
fn field_name(pool: &DescriptorPool, id: FieldId) -> String {
    let field = &pool[id];
    let group = field.message_type.filter(|_| pool.is_group_like(id));
    let name = group.map_or(&field.name, |message| &pool[message].name);
    let capitalized = underscores_to_camel_case(name, true);
    if FORBIDDEN_FIELD_NAMES.contains(&capitalized.as_str()) {
        return format!("{name}#");
    }
    name.clone()
}

/// Name of a field in upper camel case.
pub fn capitalized_field_name(pool: &DescriptorPool, id: FieldId) -> String {
    underscores_to_camel_case(&field_name(pool, id), true)
}

/// Name of a field in lower camel case.
pub fn camel_case_field_name(pool: &DescriptorPool, id: FieldId) -> String {
    let name = underscores_to_camel_case(&field_name(pool, id), false);
    if name.starts_with(|c: char| c.is_ascii_digit()) {
        return format!("_{name}");
    }
    name
}

/// Name of the constant for an extension.
pub fn extension_name(pool: &DescriptorPool, id: FieldId) -> String {
    let mut name = underscores_to_camel_case(&field_name(pool, id), false);
    if RESERVED_NAMES.contains(&name.as_str()) {
        name.push('_');
    }
    name
}

/// Part of the names of the variables for the descriptor of a message.
pub fn static_identifier(full_name: &str) -> String {
    format!("static_{}", full_name.replace('.', "_"))
}

/// Name of the constant with the number of a field.
pub fn field_constant_name(field_name: &str) -> String {
    format!("{}_FIELD_NUMBER", field_name.to_ascii_uppercase())
}

pub fn is_kotlin_keyword(name: &str) -> bool {
    KOTLIN_KEYWORDS.contains(&name)
}

/// Quotes the parts of a qualified name that are keywords in Kotlin.
pub fn escape_kotlin_keywords(name: &str) -> String {
    let parts = name.split('.').map(|part| {
        if is_kotlin_keyword(part) {
            format!("`{part}`")
        } else {
            part.to_string()
        }
    });
    parts.collect::<Vec<_>>().join(".")
}

/// The name Kotlin gives to the property with a getter `getName`.
pub fn kotlin_property_name(capitalized_name: &str) -> String {
    let capitals = capitalized_name.bytes().take_while(u8::is_ascii_uppercase);
    let mut lowered = capitals.count();
    if lowered > 1 && lowered < capitalized_name.len() {
        lowered -= 1;
    }
    let (start, end) = capitalized_name.split_at(lowered);
    start.to_ascii_lowercase() + end
}

/// Name of the function that builds a message in the Kotlin DSL.
pub fn kotlin_factory_name(message_name: &str) -> String {
    let mut name = to_camel_case(message_name, true);
    if is_kotlin_keyword(&name) {
        name.push('_');
    }
    name
}

/// Directory for the files of a package, with a slash at the end.
pub fn package_directory(package: &str) -> String {
    if package.is_empty() {
        return String::new();
    }
    package.replace('.', "/") + "/"
}
