//! The types of fields in Java.

use protoc_rs_analyzer::pool::Field;
use protoc_rs_schema::FieldType;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum JavaType {
    Int,
    Long,
    Float,
    Double,
    Boolean,
    String,
    Bytes,
    Enum,
    Message,
}

impl JavaType {
    pub fn of(field: &Field) -> Self {
        match field.kind() {
            FieldType::Int32
            | FieldType::Uint32
            | FieldType::Sint32
            | FieldType::Fixed32
            | FieldType::Sfixed32 => Self::Int,
            FieldType::Int64
            | FieldType::Uint64
            | FieldType::Sint64
            | FieldType::Fixed64
            | FieldType::Sfixed64 => Self::Long,
            FieldType::Float => Self::Float,
            FieldType::Double => Self::Double,
            FieldType::Bool => Self::Boolean,
            FieldType::String => Self::String,
            FieldType::Bytes => Self::Bytes,
            FieldType::Enum => Self::Enum,
            FieldType::Group | FieldType::Message => Self::Message,
        }
    }

    /// Name of the type, which is empty for enums and messages.
    pub fn primitive_name(self) -> &'static str {
        match self {
            Self::Int => "int",
            Self::Long => "long",
            Self::Float => "float",
            Self::Double => "double",
            Self::Boolean => "boolean",
            _ => self.boxed_name(),
        }
    }

    /// Name of the class for values of the type, which is empty for enums and
    /// messages.
    pub fn boxed_name(self) -> &'static str {
        match self {
            Self::Int => "java.lang.Integer",
            Self::Long => "java.lang.Long",
            Self::Float => "java.lang.Float",
            Self::Double => "java.lang.Double",
            Self::Boolean => "java.lang.Boolean",
            Self::String => "java.lang.String",
            Self::Bytes => "com.google.protobuf.ByteString",
            Self::Enum | Self::Message => "",
        }
    }

    /// Name of the type in Kotlin, which is empty for enums and messages.
    pub fn kotlin_name(self) -> &'static str {
        match self {
            Self::Int => "kotlin.Int",
            Self::Long => "kotlin.Long",
            Self::Float => "kotlin.Float",
            Self::Double => "kotlin.Double",
            Self::Boolean => "kotlin.Boolean",
            Self::String => "kotlin.String",
            Self::Bytes => "com.google.protobuf.ByteString",
            Self::Enum | Self::Message => "",
        }
    }

    /// Part of the names of the list classes for numbers, such as `Int` for
    /// `IntList`.
    pub fn list_name(self) -> Option<&'static str> {
        match self {
            Self::Int => Some("Int"),
            Self::Long => Some("Long"),
            Self::Float => Some("Float"),
            Self::Double => Some("Double"),
            Self::Boolean => Some("Boolean"),
            _ => None,
        }
    }

    /// Whether the field is neither an enum, a message nor a string.
    pub fn is_primitive(self) -> bool {
        !matches!(self, Self::String | Self::Enum | Self::Message)
    }

    pub fn is_reference(self) -> bool {
        matches!(
            self,
            Self::String | Self::Bytes | Self::Enum | Self::Message
        )
    }
}

/// Part of the names of methods that read and write a type, such as `SInt32`.
pub fn wire_method_name(field_type: FieldType) -> &'static str {
    match field_type {
        FieldType::Int32 => "Int32",
        FieldType::Uint32 => "UInt32",
        FieldType::Sint32 => "SInt32",
        FieldType::Fixed32 => "Fixed32",
        FieldType::Sfixed32 => "SFixed32",
        FieldType::Int64 => "Int64",
        FieldType::Uint64 => "UInt64",
        FieldType::Sint64 => "SInt64",
        FieldType::Fixed64 => "Fixed64",
        FieldType::Sfixed64 => "SFixed64",
        FieldType::Float => "Float",
        FieldType::Double => "Double",
        FieldType::Bool => "Bool",
        FieldType::String => "String",
        FieldType::Bytes => "Bytes",
        FieldType::Enum => "Enum",
        FieldType::Group => "Group",
        FieldType::Message => "Message",
    }
}

/// The constant of `WireFormat.FieldType` for a type.
pub fn wire_type_constant(field_type: FieldType) -> String {
    wire_method_name(field_type).to_ascii_uppercase()
}

/// Encoded size of the types for which it is always the same.
pub fn fixed_size(field_type: FieldType) -> Option<usize> {
    match field_type {
        FieldType::Fixed32 | FieldType::Sfixed32 | FieldType::Float => Some(4),
        FieldType::Fixed64 | FieldType::Sfixed64 | FieldType::Double => Some(8),
        FieldType::Bool => Some(1),
        _ => None,
    }
}

/// The tag in front of a field, as the signed number Java uses.
pub fn tag(field: &Field) -> i32 {
    if field.is_packed() {
        packed_tag(field)
    } else {
        unpacked_tag(field)
    }
}

/// The tag for the packed encoding of a field.
pub fn packed_tag(field: &Field) -> i32 {
    (field.number << 3) | 2
}

/// The tag of a single value of a field.
pub fn unpacked_tag(field: &Field) -> i32 {
    let wire_type = match field.kind() {
        FieldType::Fixed64 | FieldType::Sfixed64 | FieldType::Double => 1,
        FieldType::String | FieldType::Bytes | FieldType::Message => 2,
        FieldType::Group => 3,
        FieldType::Fixed32 | FieldType::Sfixed32 | FieldType::Float => 5,
        _ => 0,
    };
    (field.number << 3) | wire_type
}

/// Encoded size of the tags of a field. Groups have two.
pub fn tag_size(field: &Field) -> usize {
    let bits = 32 - ((field.number as u32) << 3).leading_zeros();
    let size = bits.div_ceil(7) as usize;
    if field.kind() == FieldType::Group {
        size * 2
    } else {
        size
    }
}
