//! Names of files, classes, fields and so on in the generated code.

use crate::analyzer::pool::{
    DescriptorPool, EnumId, EnumValueId, FieldId, File, FileId, MessageId, OneofId,
};
use crate::generator::strip_proto;
use crate::languages::objc::field_types::{fragment, is_object, map_fields};
use crate::languages::objc::prefixes::Prefixes;
use crate::languages::objc::reserved_words::is_reserved_word;
use crate::schema::FieldType;

/// Words that are written in capital letters.
const UPPERCASE_WORDS: [&str; 3] = ["url", "http", "https"];

/// Files whose generated code is part of the runtime library.
const BUNDLED_FILES: [&str; 10] = [
    "google/protobuf/any.proto",
    "google/protobuf/api.proto",
    "google/protobuf/duration.proto",
    "google/protobuf/empty.proto",
    "google/protobuf/field_mask.proto",
    "google/protobuf/source_context.proto",
    "google/protobuf/struct.proto",
    "google/protobuf/timestamp.proto",
    "google/protobuf/type.proto",
    "google/protobuf/wrappers.proto",
];

pub fn is_bundled_file(file: &File) -> bool {
    BUNDLED_FILES.contains(&file.name.as_str())
}

/// Splits a name into words. A word also ends before and after digits and
/// before a capital letter that follows a small one.
fn words_of(name: &str) -> Vec<String> {
    #[derive(PartialEq, Eq)]
    enum Kind {
        Digit,
        Lower,
        Upper,
        Other,
    }
    let mut words = Vec::new();
    let mut word = String::new();
    let mut last = Kind::Other;
    for c in name.chars() {
        let (kind, continues) = match c {
            '0'..='9' => (Kind::Digit, last == Kind::Digit),
            'a'..='z' => (Kind::Lower, matches!(last, Kind::Lower | Kind::Upper)),
            'A'..='Z' => (Kind::Upper, last == Kind::Upper),
            _ => {
                last = Kind::Other;
                continue;
            }
        };
        if !continues {
            words.push(std::mem::take(&mut word));
        }
        word.push(c.to_ascii_lowercase());
        last = kind;
    }
    words.push(word);
    words.retain(|word| !word.is_empty());
    words
}

/// The text with its first character as a capital letter.
fn capitalized(text: &str) -> String {
    let mut text = text.to_string();
    if let Some(first) = text.get_mut(..1) {
        first.make_ascii_uppercase();
    }
    text
}

fn upper_camel_case(name: &str) -> String {
    let words = words_of(name).into_iter().map(|word| {
        if UPPERCASE_WORDS.contains(&word.as_str()) {
            word.to_ascii_uppercase()
        } else {
            capitalized(&word)
        }
    });
    words.collect()
}

fn lower_camel_case(name: &str) -> String {
    let mut result = upper_camel_case(name);
    let starts_with_uppercase_word = words_of(name)
        .first()
        .is_some_and(|word| UPPERCASE_WORDS.contains(&word.as_str()));
    if !starts_with_uppercase_word {
        if let Some(first) = result.get_mut(..1) {
            first.make_ascii_lowercase();
        }
    }
    result
}

pub fn package_to_camel_case(package: &str) -> String {
    let parts = package.split('.').map(upper_camel_case);
    let parts: Vec<String> = parts.filter(|part| !part.is_empty()).collect();
    parts.join("_")
}

/// Adds a prefix unless the name has it, and a suffix if the result is
/// reserved.
fn sanitized(prefix: &str, name: &str, suffix: &str) -> String {
    let has_prefix = name
        .strip_prefix(prefix)
        .is_some_and(|rest| rest.starts_with(|c: char| c.is_ascii_uppercase()));
    let mut result = match has_prefix {
        true => name.to_string(),
        false => format!("{prefix}{name}"),
    };
    if is_reserved_identifier(&result) || is_reserved_word(&result) {
        result.push_str(suffix);
    }
    result
}

/// Whether the name is reserved in C because of how it starts.
fn is_reserved_identifier(name: &str) -> bool {
    let after = name.strip_prefix('_').unwrap_or_default();
    name.len() > 2 && after.starts_with(|c: char| c.is_ascii_uppercase() || c == '_')
}

/// Whether nothing or something else than a small letter follows a word.
fn ends_word(rest: &str) -> bool {
    !rest.starts_with(|c: char| c.is_ascii_lowercase())
}

/// Whether the name makes the compiler believe that the caller owns the
/// result.
pub fn is_retained_name(name: &str) -> bool {
    let mut words = ["new", "alloc", "copy", "mutableCopy"].iter();
    words
        .find_map(|word| name.strip_prefix(word))
        .is_some_and(ends_word)
}

/// Whether the name makes the compiler believe that it is an initializer.
pub fn is_init_name(name: &str) -> bool {
    name.strip_prefix("init").is_some_and(ends_word)
}

fn split_path(path: &str) -> (&str, &str) {
    path.rsplit_once('/').unwrap_or(("", path))
}

/// Path of the generated files without their extension.
pub fn file_path(file: &File) -> String {
    let (directory, _) = split_path(&file.name);
    let base_name = file_base_name(file);
    match directory {
        "" => base_name,
        _ => format!("{directory}/{base_name}"),
    }
}

/// The part of [`file_path`] after the directory.
pub fn file_base_name(file: &File) -> String {
    let (_, base_name) = split_path(&file.name);
    upper_camel_case(strip_proto(base_name))
}

/// Turns the short name of an enum value back into the style of `.proto`
/// files, as the runtime does.
pub fn undo_enum_value_name(name: &str) -> String {
    let mut result = String::new();
    for (i, c) in name.chars().enumerate() {
        if i > 0 && c.is_ascii_uppercase() {
            result.push('_');
        }
        result.push(c.to_ascii_uppercase());
    }
    result
}

/// Makes names for elements of a pool.
pub struct Names<'a> {
    pool: &'a DescriptorPool,
    prefixes: Prefixes<'a>,
}

impl<'a> Names<'a> {
    pub fn new(pool: &'a DescriptorPool, prefixes: Prefixes<'a>) -> Self {
        Self { pool, prefixes }
    }

    pub fn pool(&self) -> &'a DescriptorPool {
        self.pool
    }

    pub fn file_prefix(&self, file: FileId) -> String {
        self.prefixes.of_file(&self.pool[file]).text
    }

    /// Name of the class that holds what belongs to the file as a whole.
    pub fn root_class(&self, file: FileId) -> String {
        let prefix = self.file_prefix(file);
        let name = file_base_name(&self.pool[file]) + "Root";
        sanitized(&prefix, &name, "_RootClass")
    }

    /// A name for the file that no other file has.
    pub fn unique_symbol(&self, file: FileId, suffix: &str) -> String {
        let parts = [
            self.file_prefix(file),
            package_to_camel_case(&self.pool[file].package),
            self.root_class(file),
            suffix.to_string(),
        ];
        let parts: Vec<String> = parts.into_iter().filter(|part| !part.is_empty()).collect();
        sanitized("", &parts.join("_"), "_")
    }

    /// Names of a type and the messages around it.
    fn nested_name(&self, parent: Option<MessageId>, name: &str) -> String {
        match parent {
            Some(parent) => {
                let node = &self.pool[parent];
                let scope = self.nested_name(node.containing_type, &node.name);
                format!("{scope}_{name}")
            }
            None => name.to_string(),
        }
    }

    pub fn class(&self, message: MessageId) -> String {
        let node = &self.pool[message];
        let prefix = self.file_prefix(node.file);
        let name = self.nested_name(node.containing_type, &node.name);
        sanitized(&prefix, &name, "_Class")
    }

    pub fn enumeration(&self, id: EnumId) -> String {
        let node = &self.pool[id];
        let prefix = self.file_prefix(node.file);
        let name = self.nested_name(node.containing_type, &node.name);
        sanitized(&prefix, &name, "_Enum")
    }

    pub fn enum_value(&self, id: EnumValueId) -> String {
        let value = &self.pool[id];
        let parent = self.enumeration(value.parent);
        let name = format!("{parent}_{}", upper_camel_case(&value.name));
        sanitized("", &name, "_Value")
    }

    /// Name of an enum value without the name of the enum.
    pub fn short_enum_value(&self, id: EnumValueId) -> String {
        let prefix = self.enumeration(self.pool[id].parent) + "_";
        let name = self.enum_value(id);
        match name.strip_prefix(&prefix) {
            Some(short) => short.to_string(),
            None => name,
        }
    }

    /// Name of a field in text format.
    pub fn text_format_field(&self, id: FieldId) -> &'a str {
        let field = &self.pool[id];
        let group = field.message_type.filter(|_| self.pool.is_group_like(id));
        group.map_or(&field.name, |message| &self.pool[message].name)
    }

    /// The class that has the method for an extension.
    pub fn extension_class(&self, id: FieldId) -> String {
        let extension = &self.pool[id];
        match extension.extension_scope {
            Some(scope) => self.class(scope),
            None => self.root_class(extension.file),
        }
    }

    /// Name of the function that returns the descriptor of an extension.
    pub fn extension_function(&self, id: FieldId) -> String {
        let extension = &self.pool[id];
        let name = upper_camel_case(self.text_format_field(id));
        let scope = match extension.extension_scope {
            Some(scope) => self.class(scope),
            None => {
                let file = &self.pool[extension.file];
                let prefix = self.prefixes.of_file(file);
                let package = package_to_camel_case(&file.package);
                match prefix.text.as_str() {
                    "" if prefix.is_from_package => {
                        return sanitized("", &format!("extension_{name}"), "_Extension");
                    }
                    "" => package,
                    text if prefix.is_from_package => {
                        text.strip_suffix('_').unwrap_or(text).to_string()
                    }
                    text => format!("{text}_{package}"),
                }
            }
        };
        sanitized("", &format!("{scope}_extension_{name}"), "_Extension")
    }

    /// Name of the method that returns the descriptor of an extension.
    pub fn extension_method(&self, id: FieldId) -> String {
        let name = lower_camel_case(self.text_format_field(id));
        sanitized("", &name, "_Extension")
    }

    pub fn field(&self, id: FieldId) -> String {
        let mut name = lower_camel_case(self.text_format_field(id));
        if self.pool[id].is_repeated() && !self.pool.is_map(id) {
            name += "Array";
        } else if name.ends_with("Array") {
            name += "_p";
        }
        sanitized("", &name, "_p")
    }

    pub fn capitalized_field(&self, id: FieldId) -> String {
        capitalized(&self.field(id))
    }

    /// Turns the name of a field back into the style of `.proto` files, as
    /// the runtime does.
    pub fn undo_field_name(&self, name: &str, id: FieldId) -> String {
        let mut name = name.strip_suffix("_p").unwrap_or(name);
        if self.pool[id].is_repeated() {
            name = name.strip_suffix("Array").unwrap_or(name);
        }
        if self.pool.is_group_like(id) {
            return capitalized(name);
        }
        let mut result = String::new();
        for (i, c) in name.chars().enumerate() {
            if i > 0 && c.is_ascii_uppercase() {
                result.push('_');
            }
            result.push(c.to_ascii_lowercase());
        }
        result
    }

    /// Type of the elements of a collection of objects.
    fn element_type(&self, id: FieldId) -> String {
        let field = &self.pool[id];
        match (field.kind(), field.message_type) {
            (FieldType::String, _) => "NSString*".to_string(),
            (_, Some(message)) => self.class(message) + "*",
            _ => "NSData*".to_string(),
        }
    }

    /// Type of the value of a field with a space or `*` after it. Generics
    /// are the types of the elements of collections.
    pub fn field_type(&self, id: FieldId, has_generics: bool) -> String {
        let field = &self.pool[id];
        let generics = |key: &str, element: FieldId| match has_generics {
            true => format!("<{key}{}>", self.element_type(element)),
            false => String::new(),
        };
        if let Some((key, value)) = map_fields(self.pool, id) {
            let key = self.pool[key].kind();
            let value_type = self.pool[value].kind();
            if is_object(value_type) && key == FieldType::String {
                let generics = generics("NSString*, ", value);
                return format!("NSMutableDictionary{generics} *");
            }
            let key = match key {
                FieldType::String => "String",
                _ => fragment(key),
            };
            let generics = match is_object(value_type) {
                true => generics("", value),
                false => String::new(),
            };
            return format!("GPB{key}{}Dictionary{generics} *", fragment(value_type));
        }
        if field.is_repeated() {
            return match is_object(field.kind()) {
                true => format!("NSMutableArray{} *", generics("", id)),
                false => format!("GPB{}Array *", fragment(field.kind())),
            };
        }
        let name = match field.kind() {
            FieldType::Int32 | FieldType::Sint32 | FieldType::Sfixed32 => "int32_t ",
            FieldType::Uint32 | FieldType::Fixed32 => "uint32_t ",
            FieldType::Int64 | FieldType::Sint64 | FieldType::Sfixed64 => "int64_t ",
            FieldType::Uint64 | FieldType::Fixed64 => "uint64_t ",
            FieldType::Float => "float ",
            FieldType::Double => "double ",
            FieldType::Bool => "BOOL ",
            FieldType::String => "NSString *",
            FieldType::Bytes => "NSData *",
            FieldType::Enum => {
                let name = field.enum_type.map(|id| self.enumeration(id));
                return name.unwrap_or_default() + " ";
            }
            FieldType::Group | FieldType::Message => {
                let name = field.message_type.map(|id| self.class(id));
                return name.unwrap_or_default() + " *";
            }
        };
        name.to_string()
    }

    pub fn oneof(&self, id: OneofId) -> String {
        lower_camel_case(&self.pool[id].name)
    }

    pub fn capitalized_oneof(&self, id: OneofId) -> String {
        capitalized(&self.oneof(id))
    }

    /// Name of the enum that tells which field of a oneof is set.
    pub fn oneof_enum(&self, id: OneofId) -> String {
        let oneof = &self.pool[id];
        let class = self.class(oneof.containing_type);
        format!("{class}_{}_OneOfCase", upper_camel_case(&oneof.name))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camel_case_splits_words_at_digits_and_capital_letters() {
        // Arrange
        let names = ["foo_bar2baz", "HTTPUrl", "url_id", "a__B", "fooHTTP"];

        // Act
        let converted = names.map(|name| (upper_camel_case(name), lower_camel_case(name)));

        // Assert
        let expected = [
            ("FooBar2Baz", "fooBar2Baz"),
            ("Httpurl", "httpurl"),
            ("URLId", "URLId"),
            ("AB", "aB"),
            ("FooHTTP", "fooHTTP"),
        ];
        assert_eq!(
            converted,
            expected.map(|(upper, lower)| (upper.to_string(), lower.to_string()))
        );
    }

    #[test]
    fn prefixes_are_only_left_out_before_capital_letters() {
        // Arrange
        let names = ["ABCFoo", "ABCfoo", "ABC", "Foo"];

        // Act
        let names = names.map(|name| sanitized("ABC", name, "_Class"));

        // Assert
        assert_eq!(names, ["ABCFoo", "ABCABCfoo", "ABCABC", "ABCFoo"]);
    }

    #[test]
    fn reserved_names_get_a_suffix() {
        // Arrange
        let names = ["description", "_Foo", "__a", "_a", "foo"];

        // Act
        let names = names.map(|name| sanitized("", name, "_p"));

        // Assert
        assert_eq!(names, ["description_p", "_Foo_p", "__a_p", "_a", "foo"]);
    }

    #[test]
    fn names_that_start_with_a_special_word_are_found() {
        // Arrange
        let names = ["new", "newFoo", "newton", "copy_a", "mutableCopyX", "renew"];

        // Act
        let retained = names.map(is_retained_name);

        // Assert
        assert_eq!(retained, [true, true, false, true, true, false]);
    }
}
