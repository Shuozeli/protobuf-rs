//! Names of the C++ classes, functions and constants.

use crate::analyzer::pool::{EnumId, EnumValueId, FieldId, FileId, MessageId};
use crate::schema::UnknownValue;
use crate::schema::{FileOptions, UnknownFieldSet};

use crate::languages::cpp::context::Context;

const KEYWORDS: &[&str] = &[
    "NULL",
    "alignas",
    "alignof",
    "and",
    "and_eq",
    "asm",
    "assert",
    "auto",
    "bitand",
    "bitor",
    "bool",
    "break",
    "case",
    "catch",
    "char",
    "class",
    "compl",
    "const",
    "constexpr",
    "const_cast",
    "continue",
    "decltype",
    "default",
    "delete",
    "do",
    "double",
    "dynamic_cast",
    "else",
    "enum",
    "explicit",
    "export",
    "extern",
    "false",
    "float",
    "for",
    "friend",
    "goto",
    "if",
    "inline",
    "int",
    "long",
    "mutable",
    "namespace",
    "new",
    "noexcept",
    "not",
    "not_eq",
    "nullptr",
    "operator",
    "or",
    "or_eq",
    "private",
    "protected",
    "public",
    "register",
    "reinterpret_cast",
    "return",
    "short",
    "signed",
    "sizeof",
    "static",
    "static_assert",
    "static_cast",
    "struct",
    "switch",
    "template",
    "this",
    "thread_local",
    "throw",
    "true",
    "try",
    "typedef",
    "typeid",
    "typename",
    "union",
    "unsigned",
    "using",
    "virtual",
    "void",
    "volatile",
    "wchar_t",
    "while",
    "xor",
    "xor_eq",
    "char8_t",
    "char16_t",
    "char32_t",
    "concept",
    "consteval",
    "constinit",
    "co_await",
    "co_return",
    "co_yield",
    "requires",
];

/// Methods of every message that a type could hide.
const MESSAGE_METHODS: &[&str] = &[
    "GetDescriptor",
    "GetReflection",
    "default_instance",
    "Swap",
    "UnsafeArenaSwap",
    "New",
    "CopyFrom",
    "MergeFrom",
    "IsInitialized",
    "GetMetadata",
    "Clear",
];

/// Methods without parameters, which an accessor could hide.
const NULLARY_METHODS: &[&str] = &[
    "unknown_fields",
    "mutable_unknown_fields",
    "descriptor",
    "default_instance",
];

/// Number of the extension `pb.file.cpp` of `FileOptions`.
const CPP_FILE_OPTIONS: u32 = 990;

fn is_keyword(name: &str) -> bool {
    KEYWORDS.contains(&name)
}

fn escape_if(conflict: bool, name: &str) -> String {
    if conflict {
        format!("{name}_")
    } else {
        name.to_string()
    }
}

fn type_name(name: &str) -> String {
    escape_if(is_keyword(name) || MESSAGE_METHODS.contains(&name), name)
}

pub fn escape_keyword(name: &str) -> String {
    escape_if(is_keyword(name), name)
}

/// Camel case where the letter after a digit is upper case.
pub fn camel_case(input: &str, upper_first: bool) -> String {
    let mut out = String::new();
    let mut upper_next = upper_first;
    for c in input.chars() {
        match c {
            'a'..='z' if upper_next => out.push(c.to_ascii_uppercase()),
            'a'..='z' | 'A'..='Z' | '0'..='9' => out.push(c),
            _ => {}
        }
        upper_next = !c.is_ascii_alphabetic();
    }
    out
}

/// Turns a file name into something that can be part of an identifier.
pub fn file_name_identifier(name: &str) -> String {
    let mut out = String::new();
    for byte in name.bytes() {
        if byte.is_ascii_alphanumeric() {
            out.push(char::from(byte));
        } else {
            out.push_str(&format!("_{byte:x}"));
        }
    }
    out
}

fn last_bytes(fields: &UnknownFieldSet, number: u32) -> Option<&[u8]> {
    let mut fields = fields.fields.iter().rev();
    fields.find_map(|field| match &field.value {
        UnknownValue::LengthDelimited(bytes) if field.number == number => Some(bytes.as_slice()),
        _ => None,
    })
}

/// The namespace set with the option `(pb.file.cpp).namespace`.
fn namespace_option(options: &FileOptions) -> Option<String> {
    let extension = last_bytes(&options.unknown_fields, CPP_FILE_OPTIONS)?;
    let fields = UnknownFieldSet::from_bytes(extension).ok()?;
    let namespace = last_bytes(&fields, 1)?;
    Some(String::from_utf8_lossy(namespace).into_owned())
}

impl Context<'_> {
    pub fn validate_namespace(&self, file: FileId) -> Result<(), String> {
        let options = self.pool[file].settings.options.as_ref();
        let Some(namespace) = options.and_then(namespace_option) else {
            return Ok(());
        };
        if namespace.starts_with("::") {
            return Err(format!("Namespace {namespace} can not start with `::`."));
        }
        let valid = |name: &str| name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_');
        if !namespace.split("::").all(valid) {
            return Err(format!(
                "Namespace {namespace} contains invalid characters."
            ));
        }
        Ok(())
    }

    /// The namespace of a file, such as `::a::b`, or nothing.
    pub fn namespace(&self, file: FileId) -> String {
        let options = self.pool[file].settings.options.as_ref();
        if let Some(namespace) = options.and_then(namespace_option) {
            return if namespace.is_empty() {
                namespace
            } else {
                format!("::{namespace}")
            };
        }
        let words = self.pool[file].package.split('.');
        let words = words.filter(|word| !word.is_empty()).map(escape_keyword);
        words.map(|word| format!("::{word}")).collect()
    }

    /// A name declared in the namespace of a file.
    pub fn file_symbol(&self, file: FileId, name: &str) -> String {
        format!("{}::{name}", self.namespace(file))
    }

    /// A name that no other file uses.
    pub fn unique_name(&self, name: &str, file: FileId) -> String {
        format!("{name}_{}", file_name_identifier(&self.pool[file].name))
    }

    pub fn descriptor_table(&self, file: FileId) -> String {
        self.unique_name("descriptor_table", file)
    }

    pub fn class_name(&self, message: MessageId) -> String {
        let node = &self.pool[message];
        let mut name = String::new();
        if let Some(parent) = node.containing_type {
            name = self.class_name(parent) + "_";
        }
        name.push_str(&node.name);
        if self.pool.is_map_entry(message) {
            name.push_str("_DoNotUse");
        }
        type_name(&name)
    }

    pub fn qualified_class_name(&self, message: MessageId) -> String {
        self.file_symbol(self.pool[message].file, &self.class_name(message))
    }

    pub fn enum_name(&self, id: EnumId) -> String {
        let node = &self.pool[id];
        match node.containing_type {
            Some(parent) => format!("{}_{}", self.class_name(parent), node.name),
            None => type_name(&node.name),
        }
    }

    pub fn qualified_enum_name(&self, id: EnumId) -> String {
        self.file_symbol(self.pool[id].file, &self.enum_name(id))
    }

    /// Name of an enum in the class or namespace it is declared in.
    pub fn local_enum_name(&self, id: EnumId) -> String {
        type_name(&self.pool[id].name)
    }

    /// Name of a message in the class it is declared in.
    pub fn local_class_name(&self, message: MessageId) -> String {
        type_name(&self.pool[message].name)
    }

    pub fn enum_value_name(&self, value: EnumValueId) -> String {
        escape_keyword(&self.pool[value].name)
    }

    pub fn extension_name(&self, extension: FieldId) -> String {
        let node = &self.pool[extension];
        let name = node.name.as_str();
        match node.extension_scope {
            Some(scope) => {
                let conflict = NULLARY_METHODS.contains(&name) || name == "swap";
                let name = escape_if(is_keyword(name) || conflict, name);
                format!("{}::{name}", self.class_name(scope))
            }
            None => escape_if(is_keyword(name) || name == "swap", name),
        }
    }

    /// The object that holds the default instance of a message.
    pub fn globals_name(&self, message: MessageId) -> String {
        format!("{}_globals_", self.class_name(message))
    }

    pub fn qualified_globals_name(&self, message: MessageId) -> String {
        self.file_symbol(self.pool[message].file, &self.globals_name(message))
    }

    pub fn globals_type(&self, message: MessageId) -> String {
        format!("{}GlobalsTypeInternal", self.class_name(message))
    }

    /// Name used by the accessors of a field.
    pub fn field_name(&self, field: FieldId) -> String {
        let node = &self.pool[field];
        let parent = node.containing_type.map(|id| &self.pool[id]);
        let options = parent.and_then(|parent| parent.settings.options.as_ref());
        let allows_descriptor =
            options.is_some_and(|o| o.no_standard_descriptor_accessor == Some(true));
        if node.name == "descriptor" && allows_descriptor {
            return node.name.clone();
        }
        let name = node.name.to_ascii_lowercase();
        let conflict = is_keyword(&name) || NULLARY_METHODS.contains(&name.as_str());
        escape_if(conflict, &name)
    }

    pub fn field_member(&self, field: FieldId) -> String {
        let name = self.field_name(field);
        match self.real_oneof(field) {
            Some(oneof) => format!("_impl_.{}_.{name}_", self.pool[oneof].name),
            None => format!("_impl_.{name}_"),
        }
    }

    /// Constant for a field in the enum of the cases of its oneof.
    pub fn oneof_case(&self, field: FieldId) -> String {
        format!("k{}", camel_case(&self.pool[field].name, true))
    }

    pub fn field_constant(&self, field: FieldId) -> String {
        let node = &self.pool[field];
        let mut name = format!("k{}FieldNumber", camel_case(&node.name, true));
        let parent = node.containing_type.filter(|_| !node.is_extension);
        if parent.is_some_and(|parent| self.has_ambiguous_name(parent, field)) {
            name.push_str(&format!("_{}", node.number));
        }
        name
    }

    /// Name of an accessor that must not collide with the one of a field.
    pub fn safe_function_name(&self, message: MessageId, field: FieldId, prefix: &str) -> String {
        let name = self.pool[field].name.to_ascii_lowercase();
        let mut function = format!("{prefix}{name}");
        if self.pool.find_field_by_name(message, &function).is_some() {
            function.push_str("__");
        } else if is_keyword(&name) {
            function.push('_');
        }
        function
    }

    /// Constant that holds the default value of a string field.
    pub fn default_constant(&self, field: FieldId) -> String {
        let name = self.field_name(field);
        format!("_i_give_permission_to_break_this_code_default_{name}_")
    }
}
