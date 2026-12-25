//! Properties of fields that decide which code they get.

use crate::analyzer::pool::{DefaultValue, FieldId, MessageId, OneofId, ValueKind};
use crate::generator::number_format::{c_escape, simple_dtoa, simple_ftoa};
use crate::schema::{FieldCType, FieldType, Utf8Validation};

use crate::languages::cpp::context::{feature, Context};

/// How the accessors of a string field represent it.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum StringType {
    View,
    Cord,
    String,
}

/// The accessors of a repeated field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RepeatedType {
    Legacy,
    Proxy,
}

const PROXY: i32 = 2;

/// C++ type of a value. Messages have none.
pub fn primitive_type(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::Int32 => "::int32_t",
        ValueKind::Int64 => "::int64_t",
        ValueKind::Uint32 => "::uint32_t",
        ValueKind::Uint64 => "::uint64_t",
        ValueKind::Double => "double",
        ValueKind::Float => "float",
        ValueKind::Bool => "bool",
        ValueKind::Enum => "int",
        ValueKind::String => "::std::string",
        ValueKind::Message => "",
    }
}

/// Name of a type as part of the methods of `WireFormatLite`.
pub fn declared_type(field_type: FieldType) -> &'static str {
    match field_type {
        FieldType::Int32 => "Int32",
        FieldType::Int64 => "Int64",
        FieldType::Uint32 => "UInt32",
        FieldType::Uint64 => "UInt64",
        FieldType::Sint32 => "SInt32",
        FieldType::Sint64 => "SInt64",
        FieldType::Fixed32 => "Fixed32",
        FieldType::Fixed64 => "Fixed64",
        FieldType::Sfixed32 => "SFixed32",
        FieldType::Sfixed64 => "SFixed64",
        FieldType::Float => "Float",
        FieldType::Double => "Double",
        FieldType::Bool => "Bool",
        FieldType::Enum => "Enum",
        FieldType::String => "String",
        FieldType::Bytes => "Bytes",
        FieldType::Group => "Group",
        FieldType::Message => "Message",
    }
}

/// Size of the encoded type if it is always the same.
pub fn fixed_size(field_type: FieldType) -> Option<usize> {
    match field_type {
        FieldType::Fixed32 | FieldType::Sfixed32 | FieldType::Float => Some(4),
        FieldType::Fixed64 | FieldType::Sfixed64 | FieldType::Double => Some(8),
        FieldType::Bool => Some(1),
        _ => None,
    }
}

/// How many bytes a number takes as a varint.
pub fn varint_size(value: u32) -> usize {
    let bits = 32 - (value | 1).leading_zeros();
    bits.div_ceil(7) as usize
}

/// The number as an expression, since `-2147483648` is not of type `int`.
pub fn int32_literal(number: i32) -> String {
    if number == i32::MIN {
        format!("{} - 1", number + 1)
    } else {
        number.to_string()
    }
}

fn int64_literal(number: i64) -> String {
    if number == i64::MIN {
        format!("::int64_t{{{}}} - 1", number + 1)
    } else {
        format!("::int64_t{{{number}}}")
    }
}

fn floating_literal(value: f64, type_name: &str, text: String) -> String {
    if value.is_nan() {
        format!("::std::numeric_limits<{type_name}>::quiet_NaN()")
    } else if value.is_infinite() {
        let sign = if value < 0.0 { "-" } else { "" };
        format!("{sign}::std::numeric_limits<{type_name}>::infinity()")
    } else {
        let point = if text.contains(['.', 'e', 'E']) {
            ""
        } else {
            "."
        };
        let suffix = if type_name == "float" { "f" } else { "" };
        format!("{text}{point}{suffix}")
    }
}

impl Context<'_> {
    /// The oneof the source declares the field in.
    pub fn real_oneof(&self, field: FieldId) -> Option<OneofId> {
        let node = &self.pool[field];
        node.containing_oneof.filter(|_| !node.proto3_optional)
    }

    /// Oneofs from the source, without those made for `optional` fields.
    pub fn real_oneofs(&self, message: MessageId) -> Vec<OneofId> {
        let oneofs = self.pool[message].oneofs.iter().copied();
        oneofs.filter(|id| !self.pool.is_synthetic(*id)).collect()
    }

    pub fn is_deprecated(&self, field: FieldId) -> bool {
        let options = self.pool[field].settings.options.as_ref();
        options.is_some_and(|options| options.deprecated == Some(true))
    }

    /// `None` unless the field is a string or bytes.
    pub fn string_type(&self, field: FieldId) -> Option<StringType> {
        let node = &self.pool[field];
        if node.value_kind() != ValueKind::String {
            return None;
        }
        let declared = self.declared_string_type(field);
        let has_cord = node.kind() == FieldType::Bytes && !node.is_repeated() && !node.is_extension;
        Some(match declared {
            StringType::Cord if !has_cord => StringType::String,
            declared => declared,
        })
    }

    pub fn declared_string_type(&self, field: FieldId) -> StringType {
        let ctype = self.pool[field].legacy_ctype;
        match self.field_feature(field, feature::STRING_TYPE) {
            _ if ctype == Some(FieldCType::Cord) => StringType::Cord,
            1 => StringType::View,
            2 => StringType::Cord,
            _ => StringType::String,
        }
    }

    pub fn is_cord(&self, field: FieldId) -> bool {
        self.string_type(field) == Some(StringType::Cord)
    }

    /// A string that is not a cord.
    pub fn is_string(&self, field: FieldId) -> bool {
        let string_type = self.string_type(field);
        string_type.is_some_and(|string_type| string_type != StringType::Cord)
    }

    pub fn is_micro_string(&self, field: FieldId) -> bool {
        let node = &self.pool[field];
        self.options.use_micro_strings
            && !node.is_repeated()
            && !node.is_extension
            && self.string_type(field) == Some(StringType::View)
            && !node
                .containing_type
                .is_some_and(|id| self.pool.is_map_entry(id))
    }

    /// Whether the member is an `ArenaStringPtr`.
    pub fn is_arena_string(&self, field: FieldId) -> bool {
        self.is_string(field) && !self.is_micro_string(field)
    }

    pub fn repeated_type(&self, field: FieldId) -> RepeatedType {
        if self.field_feature(field, feature::REPEATED_TYPE) == PROXY {
            RepeatedType::Proxy
        } else {
            RepeatedType::Legacy
        }
    }

    pub fn has_hasbit(&self, field: FieldId) -> bool {
        self.real_oneof(field).is_none() && !self.pool[field].is_extension
    }

    /// Whether the hasbit only says that the field may be set.
    pub fn has_hint_hasbit(&self, field: FieldId) -> bool {
        self.has_hasbit(field) && !self.pool[field].has_presence()
    }

    /// Whether the runtime has to reject invalid UTF-8 in the field or in the
    /// keys or values of the map.
    pub fn checks_utf8(&self, field: FieldId) -> bool {
        let node = &self.pool[field];
        let entry = node.message_type.filter(|_| self.pool.is_map(field));
        let has_strings = node.kind() == FieldType::String
            || entry.is_some_and(|entry| {
                let fields = self.pool[entry].fields.iter();
                let mut kinds = fields.map(|field| self.pool[*field].kind());
                kinds.any(|kind| kind == FieldType::String)
            });
        let verifies = node.settings.features.utf8_validation == Some(Utf8Validation::Verify);
        has_strings && verifies
    }

    /// Whether the field is a string that has to be valid UTF-8.
    pub fn is_strict_utf8_string(&self, field: FieldId) -> bool {
        self.pool[field].kind() == FieldType::String && self.checks_utf8(field)
    }

    pub fn is_cross_file_message(&self, field: FieldId) -> bool {
        let node = &self.pool[field];
        let message = node.message_type.map(|id| &self.pool[id]);
        message.is_some_and(|message| message.file != node.file)
    }

    /// Whether the message type of the field is only linked in when it is
    /// used elsewhere.
    pub fn is_implicit_weak(&self, field: FieldId) -> bool {
        let node = &self.pool[field];
        let (Some(message), Some(parent)) = (node.message_type, node.containing_type) else {
            return false;
        };
        self.uses_implicit_weak_fields(node.file)
            && node.kind() == FieldType::Message
            && !node.is_required()
            && !self.pool.is_map(field)
            && !node.is_extension
            && !self.is_well_known_file(self.pool[message].file)
            && self.component_of(parent) != self.component_of(message)
    }

    /// Whether unknown enum values stay in the field.
    pub fn keeps_unknown_enum_values(&self, field: FieldId) -> bool {
        self.pool[field].enum_type.is_some() && !self.pool.is_enum_field_closed(field)
    }

    fn has_zero_default(&self, field: FieldId) -> bool {
        match &self.pool[field].default_value {
            DefaultValue::Int32(value) => *value == 0,
            DefaultValue::Int64(value) => *value == 0,
            DefaultValue::Uint32(value) => *value == 0,
            DefaultValue::Uint64(value) => *value == 0,
            DefaultValue::Double(value) => *value == 0.0,
            DefaultValue::Float(value) => *value == 0.0,
            DefaultValue::Bool(value) => !value,
            DefaultValue::Enum(value) => self.pool[*value].number == 0,
            DefaultValue::String(_) | DefaultValue::Unset => false,
        }
    }

    pub fn can_clear_by_zeroing(&self, field: FieldId) -> bool {
        let node = &self.pool[field];
        !node.is_repeated() && !node.is_extension && self.has_zero_default(field)
    }

    pub fn can_initialize_by_zeroing(&self, field: FieldId) -> bool {
        let node = &self.pool[field];
        let singular = !node.is_repeated() && !node.is_extension;
        singular && (self.has_zero_default(field) || node.value_kind() == ValueKind::Message)
    }

    /// Whether the field can be swapped by copying its memory.
    pub fn has_trivial_swap(&self, field: FieldId) -> bool {
        let node = &self.pool[field];
        !node.is_repeated() && !node.is_extension && node.value_kind() != ValueKind::String
    }

    /// The default of a string field. Other fields have an empty one.
    pub fn default_string(&self, field: FieldId) -> &[u8] {
        match &self.pool[field].default_value {
            DefaultValue::String(value) => value,
            _ => &[],
        }
    }

    /// The default value as a C++ expression.
    pub fn default_value(&self, field: FieldId) -> String {
        let node = &self.pool[field];
        match &node.default_value {
            DefaultValue::Int32(value) => int32_literal(*value),
            DefaultValue::Uint32(value) => format!("{value}u"),
            DefaultValue::Int64(value) => int64_literal(*value),
            DefaultValue::Uint64(value) => format!("::uint64_t{{{value}u}}"),
            DefaultValue::Double(value) => floating_literal(*value, "double", simple_dtoa(*value)),
            DefaultValue::Float(value) => {
                floating_literal(f64::from(*value), "float", simple_ftoa(*value))
            }
            DefaultValue::Bool(value) => value.to_string(),
            DefaultValue::Enum(value) => {
                let value = &self.pool[*value];
                let enum_name = self.qualified_enum_name(value.parent);
                let number = int32_literal(value.number);
                format!("static_cast< {enum_name} >({number})")
            }
            DefaultValue::String(value) => {
                format!("\"{}\"", c_escape(value).replace('?', "\\?"))
            }
            DefaultValue::Unset => {
                let message = node.message_type.map(|id| self.qualified_class_name(id));
                let message = message.unwrap_or_default();
                format!("*{message}::internal_default_instance()")
            }
        }
    }
}
