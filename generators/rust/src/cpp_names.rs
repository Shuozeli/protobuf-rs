//! Names in the code that the C++ generator writes, which the C++ functions
//! behind the Rust code refer to.

use protoc_rs_analyzer::pool::{
    DescriptorPool, Element, EnumId, Field, FieldId, File, FileId, MessageId, ValueKind,
};
use protoc_rs_generator::{strip_proto, LanguageFeatures};
use protoc_rs_schema::{FieldType, UnknownFieldSet, UnknownValue};

const KEYWORDS: [&str; 94] = [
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

const TYPES_WITH_METHOD_NAMES: [&str; 11] = [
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

const METHODS_WITHOUT_ARGUMENTS: [&str; 4] = [
    "unknown_fields",
    "mutable_unknown_fields",
    "descriptor",
    "default_instance",
];

/// Adds an underscore to keywords and to names of a list.
fn resolve_collisions(name: &str, taken: &[&str]) -> String {
    match KEYWORDS.contains(&name) || taken.contains(&name) {
        true => format!("{name}_"),
        false => name.to_string(),
    }
}

/// The namespace set with the option `(pb.file.cpp).namespace`.
fn custom_namespace(file: &File) -> Option<String> {
    const CPP_FILE_OPTIONS: u32 = 990;
    const NAMESPACE: u32 = 1;
    let last_text = |fields: &UnknownFieldSet, number: u32| {
        let mut values = fields.fields.iter().rev().filter(|f| f.number == number);
        values.find_map(|field| match &field.value {
            UnknownValue::LengthDelimited(bytes) => Some(bytes.clone()),
            _ => None,
        })
    };
    let options = &file.settings.options.as_ref()?.unknown_fields;
    let cpp_options = last_text(options, CPP_FILE_OPTIONS)?;
    let cpp_options = UnknownFieldSet::from_bytes(&cpp_options).ok()?;
    String::from_utf8(last_text(&cpp_options, NAMESPACE)?).ok()
}

fn in_namespace(pool: &DescriptorPool, file: FileId, name: &str) -> String {
    let file = &pool[file];
    if let Some(namespace) = custom_namespace(file) {
        return match namespace.is_empty() {
            true => format!("::{name}"),
            false => format!("::{namespace}::{name}"),
        };
    }
    let parts = file.package.split('.').filter(|part| !part.is_empty());
    let namespace = parts.map(|part| format!("::{}", resolve_collisions(part, &[])));
    format!("{}::{name}", namespace.collect::<String>())
}

fn message_class(pool: &DescriptorPool, id: MessageId) -> String {
    let message = &pool[id];
    let mut name = message.name.clone();
    if let Some(parent) = message.containing_type {
        name = format!("{}_{name}", message_class(pool, parent));
    }
    if pool.is_map_entry(id) {
        name.push_str("_DoNotUse");
    }
    resolve_collisions(&name, &TYPES_WITH_METHOD_NAMES)
}

pub fn qualified_message(pool: &DescriptorPool, id: MessageId) -> String {
    in_namespace(pool, pool[id].file, &message_class(pool, id))
}

/// The message that a field belongs to.
pub fn qualified_containing_message(pool: &DescriptorPool, field: &Field) -> String {
    let message = field.containing_type;
    message.map_or_else(String::new, |id| qualified_message(pool, id))
}

fn qualified_enum(pool: &DescriptorPool, id: EnumId) -> String {
    let node = &pool[id];
    let name = match node.containing_type {
        Some(parent) => format!("{}_{}", message_class(pool, parent), node.name),
        None => resolve_collisions(&node.name, &TYPES_WITH_METHOD_NAMES),
    };
    in_namespace(pool, node.file, &name)
}

pub fn qualified_extension(pool: &DescriptorPool, extension: &Field) -> String {
    let name = match extension.extension_scope {
        Some(scope) => {
            let mut taken = METHODS_WITHOUT_ARGUMENTS.to_vec();
            taken.push("swap");
            let name = resolve_collisions(&extension.name, &taken);
            format!("{}::{name}", message_class(pool, scope))
        }
        None => resolve_collisions(&extension.name, &["swap"]),
    };
    in_namespace(pool, extension.file, &name)
}

pub fn field_name(pool: &DescriptorPool, field: &Field) -> String {
    let options = field
        .containing_type
        .and_then(|id| pool[id].settings.options.as_ref());
    let has_no_descriptor_method =
        options.is_some_and(|o| o.no_standard_descriptor_accessor == Some(true));
    if has_no_descriptor_method && field.name == "descriptor" {
        return field.name.clone();
    }
    resolve_collisions(&field.name.to_ascii_lowercase(), &METHODS_WITHOUT_ARGUMENTS)
}

/// Type of a field, or of its elements.
pub fn type_name(pool: &DescriptorPool, field: &Field) -> String {
    if let Some(id) = field.message_type {
        return qualified_message(pool, id);
    }
    if let Some(id) = field.enum_type {
        return qualified_enum(pool, id);
    }
    primitive_type_name(field.value_kind()).to_string()
}

/// Type of the elements of a repeated field. Enums are kept as numbers.
pub fn element_type_name(pool: &DescriptorPool, field: &Field) -> String {
    match field.value_kind() {
        ValueKind::Message => type_name(pool, field),
        kind => primitive_type_name(kind).to_string(),
    }
}

fn primitive_type_name(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::Int32 => "::int32_t",
        ValueKind::Int64 => "::int64_t",
        ValueKind::Uint32 => "::uint32_t",
        ValueKind::Uint64 => "::uint64_t",
        ValueKind::Double => "double",
        ValueKind::Float => "float",
        ValueKind::Bool => "bool",
        ValueKind::Enum => "int",
        ValueKind::String | ValueKind::Message => "std::string",
    }
}

pub fn header_file(pool: &DescriptorPool, file: FileId) -> String {
    format!("{}.pb.h", strip_proto(&pool[file].name))
}

/// Whether the C++ code keeps strings as `absl::Cord`.
pub struct CppStringTypes {
    features: LanguageFeatures,
}

impl CppStringTypes {
    pub fn new() -> Self {
        Self {
            features: LanguageFeatures::new("pb.cpp"),
        }
    }

    pub fn is_cord(&self, pool: &DescriptorPool, id: FieldId) -> bool {
        const STRING_TYPE: u32 = 2;
        const CORD: i32 = 2;
        let field = &pool[id];
        field.value_kind() == ValueKind::String
            && self
                .features
                .get(pool, field.file, Element::Field(id), STRING_TYPE)
                == CORD
    }

    /// Whether the accessors in the C++ code are private, because cords only
    /// work for singular `bytes` fields.
    pub fn has_private_accessors(&self, pool: &DescriptorPool, id: FieldId) -> bool {
        let field = &pool[id];
        let supports_cords =
            field.kind() == FieldType::Bytes && !field.is_repeated() && !field.is_extension;
        !supports_cords && self.is_cord(pool, id)
    }
}
