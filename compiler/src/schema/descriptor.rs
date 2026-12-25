//! Types of `google/protobuf/descriptor.proto`.
//!
//! Every message carries its own codec, see [`crate::schema::wire`].

use crate::schema::wire::{descriptor_message, FieldValue, UnknownValue};

/// Defines a closed enum with its protobuf numbers and value names.
macro_rules! descriptor_enum {
    ($(#[$meta:meta])* pub enum $name:ident { $( $variant:ident = $number:literal => $text:literal, )* }) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
        #[repr(i32)]
        pub enum $name {
            $( $variant = $number, )*
        }

        impl $name {
            pub fn from_int(value: i32) -> Option<Self> {
                match value {
                    $( $number => Some(Self::$variant), )*
                    _ => None,
                }
            }

            /// Value name as written in `descriptor.proto`.
            pub fn value_name(self) -> &'static str {
                match self {
                    $( Self::$variant => $text, )*
                }
            }
        }

        impl From<$name> for i32 {
            fn from(value: $name) -> i32 {
                value as i32
            }
        }

        impl FieldValue for $name {
            fn encode_field(&self, number: u32, out: &mut Vec<u8>) {
                i32::from(*self).encode_field(number, out);
            }

            fn decode_value(value: &UnknownValue) -> Option<Self> {
                Self::from_int(i32::decode_value(value)?)
            }
        }
    };
}

/// Language edition. Kept as a number because editions are ordered and new
/// ones may appear in descriptors produced by other tools.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub struct Edition(pub i32);

const EDITION_NAMES: &[(Edition, &str)] = &[
    (Edition::UNKNOWN, "UNKNOWN"),
    (Edition(1), "1_TEST_ONLY"),
    (Edition(2), "2_TEST_ONLY"),
    (Edition::LEGACY, "LEGACY"),
    (Edition::PROTO2, "PROTO2"),
    (Edition::PROTO3, "PROTO3"),
    (Edition::V2023, "2023"),
    (Edition::V2024, "2024"),
    (Edition::V2026, "2026"),
    (Edition::UNSTABLE, "UNSTABLE"),
    (Edition(99997), "99997_TEST_ONLY"),
    (Edition(99998), "99998_TEST_ONLY"),
    (Edition(99999), "99999_TEST_ONLY"),
    (Edition::MAX, "MAX"),
];

impl Edition {
    pub const UNKNOWN: Self = Self(0);
    pub const LEGACY: Self = Self(900);
    pub const PROTO2: Self = Self(998);
    pub const PROTO3: Self = Self(999);
    pub const V2023: Self = Self(1000);
    pub const V2024: Self = Self(1001);
    pub const V2026: Self = Self(1002);
    pub const UNSTABLE: Self = Self(9999);
    pub const MAX: Self = Self(i32::MAX);

    /// Looks up the text used in `edition = "..."`, without the `EDITION_`
    /// prefix of the enum value.
    pub fn from_name(name: &str) -> Option<Self> {
        EDITION_NAMES
            .iter()
            .find(|(_, known)| *known == name)
            .map(|(edition, _)| *edition)
    }

    /// True for proto2 and proto3.
    pub fn is_legacy(self) -> bool {
        self < Self::V2023
    }
}

impl std::fmt::Display for Edition {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match EDITION_NAMES.iter().find(|(edition, _)| edition == self) {
            Some((_, name)) => f.write_str(name),
            None => write!(f, "{}", self.0),
        }
    }
}

impl FieldValue for Edition {
    fn encode_field(&self, number: u32, out: &mut Vec<u8>) {
        self.0.encode_field(number, out);
    }

    fn decode_value(value: &UnknownValue) -> Option<Self> {
        i32::decode_value(value).map(Self)
    }
}

descriptor_enum! {
    pub enum VerificationState {
        Declaration = 0 => "DECLARATION",
        Unverified = 1 => "UNVERIFIED",
    }
}

descriptor_enum! {
    pub enum FieldType {
        Double = 1 => "TYPE_DOUBLE",
        Float = 2 => "TYPE_FLOAT",
        Int64 = 3 => "TYPE_INT64",
        Uint64 = 4 => "TYPE_UINT64",
        Int32 = 5 => "TYPE_INT32",
        Fixed64 = 6 => "TYPE_FIXED64",
        Fixed32 = 7 => "TYPE_FIXED32",
        Bool = 8 => "TYPE_BOOL",
        String = 9 => "TYPE_STRING",
        Group = 10 => "TYPE_GROUP",
        Message = 11 => "TYPE_MESSAGE",
        Bytes = 12 => "TYPE_BYTES",
        Uint32 = 13 => "TYPE_UINT32",
        Enum = 14 => "TYPE_ENUM",
        Sfixed32 = 15 => "TYPE_SFIXED32",
        Sfixed64 = 16 => "TYPE_SFIXED64",
        Sint32 = 17 => "TYPE_SINT32",
        Sint64 = 18 => "TYPE_SINT64",
    }
}

descriptor_enum! {
    pub enum FieldLabel {
        Optional = 1 => "LABEL_OPTIONAL",
        Repeated = 3 => "LABEL_REPEATED",
        Required = 2 => "LABEL_REQUIRED",
    }
}

descriptor_enum! {
    pub enum OptimizeMode {
        Speed = 1 => "SPEED",
        CodeSize = 2 => "CODE_SIZE",
        LiteRuntime = 3 => "LITE_RUNTIME",
    }
}

descriptor_enum! {
    pub enum FieldCType {
        String = 0 => "STRING",
        Cord = 1 => "CORD",
        StringPiece = 2 => "STRING_PIECE",
    }
}

descriptor_enum! {
    pub enum FieldJsType {
        JsNormal = 0 => "JS_NORMAL",
        JsString = 1 => "JS_STRING",
        JsNumber = 2 => "JS_NUMBER",
    }
}

descriptor_enum! {
    pub enum OptionRetention {
        Unknown = 0 => "RETENTION_UNKNOWN",
        Runtime = 1 => "RETENTION_RUNTIME",
        Source = 2 => "RETENTION_SOURCE",
    }
}

descriptor_enum! {
    pub enum OptionTargetType {
        Unknown = 0 => "TARGET_TYPE_UNKNOWN",
        File = 1 => "TARGET_TYPE_FILE",
        ExtensionRange = 2 => "TARGET_TYPE_EXTENSION_RANGE",
        Message = 3 => "TARGET_TYPE_MESSAGE",
        Field = 4 => "TARGET_TYPE_FIELD",
        Oneof = 5 => "TARGET_TYPE_ONEOF",
        Enum = 6 => "TARGET_TYPE_ENUM",
        EnumEntry = 7 => "TARGET_TYPE_ENUM_ENTRY",
        Service = 8 => "TARGET_TYPE_SERVICE",
        Method = 9 => "TARGET_TYPE_METHOD",
    }
}

descriptor_enum! {
    pub enum IdempotencyLevel {
        IdempotencyUnknown = 0 => "IDEMPOTENCY_UNKNOWN",
        NoSideEffects = 1 => "NO_SIDE_EFFECTS",
        Idempotent = 2 => "IDEMPOTENT",
    }
}

descriptor_enum! {
    pub enum FieldPresence {
        Unknown = 0 => "FIELD_PRESENCE_UNKNOWN",
        Explicit = 1 => "EXPLICIT",
        Implicit = 2 => "IMPLICIT",
        LegacyRequired = 3 => "LEGACY_REQUIRED",
    }
}

descriptor_enum! {
    pub enum EnumType {
        Unknown = 0 => "ENUM_TYPE_UNKNOWN",
        Open = 1 => "OPEN",
        Closed = 2 => "CLOSED",
    }
}

descriptor_enum! {
    pub enum RepeatedFieldEncoding {
        Unknown = 0 => "REPEATED_FIELD_ENCODING_UNKNOWN",
        Packed = 1 => "PACKED",
        Expanded = 2 => "EXPANDED",
    }
}

descriptor_enum! {
    pub enum Utf8Validation {
        Unknown = 0 => "UTF8_VALIDATION_UNKNOWN",
        Verify = 2 => "VERIFY",
        None = 3 => "NONE",
    }
}

descriptor_enum! {
    pub enum MessageEncoding {
        Unknown = 0 => "MESSAGE_ENCODING_UNKNOWN",
        LengthPrefixed = 1 => "LENGTH_PREFIXED",
        Delimited = 2 => "DELIMITED",
    }
}

descriptor_enum! {
    pub enum JsonFormat {
        Unknown = 0 => "JSON_FORMAT_UNKNOWN",
        Allow = 1 => "ALLOW",
        LegacyBestEffort = 2 => "LEGACY_BEST_EFFORT",
    }
}

descriptor_enum! {
    pub enum EnforceNamingStyle {
        Unknown = 0 => "ENFORCE_NAMING_STYLE_UNKNOWN",
        Style2024 = 1 => "STYLE2024",
        StyleLegacy = 2 => "STYLE_LEGACY",
        Style2026 = 3 => "STYLE2026",
    }
}

descriptor_enum! {
    pub enum DefaultSymbolVisibility {
        Unknown = 0 => "DEFAULT_SYMBOL_VISIBILITY_UNKNOWN",
        ExportAll = 1 => "EXPORT_ALL",
        ExportTopLevel = 2 => "EXPORT_TOP_LEVEL",
        LocalAll = 3 => "LOCAL_ALL",
        Strict = 4 => "STRICT",
    }
}

descriptor_enum! {
    pub enum EnforceProtoLimits {
        Unknown = 0 => "PROTO_LIMITS_UNKNOWN",
        LegacyNoExplicitLimits = 1 => "LEGACY_NO_EXPLICIT_LIMITS",
        ProtoLimits2026 = 2 => "PROTO_LIMITS2026",
    }
}

descriptor_enum! {
    pub enum AnnotationSemantic {
        None = 0 => "NONE",
        Set = 1 => "SET",
        Alias = 2 => "ALIAS",
    }
}

descriptor_enum! {
    pub enum Visibility {
        Unset = 0 => "VISIBILITY_UNSET",
        Local = 1 => "VISIBILITY_LOCAL",
        Export = 2 => "VISIBILITY_EXPORT",
    }
}

impl FieldType {
    /// Returns the protobuf wire type for this field type.
    pub fn wire_type(&self) -> WireType {
        match self {
            Self::Double | Self::Fixed64 | Self::Sfixed64 => WireType::Fixed64,
            Self::Float | Self::Fixed32 | Self::Sfixed32 => WireType::Fixed32,
            Self::Int64
            | Self::Uint64
            | Self::Int32
            | Self::Uint32
            | Self::Sint32
            | Self::Sint64
            | Self::Bool
            | Self::Enum => WireType::Varint,
            Self::String | Self::Bytes | Self::Message => WireType::LengthDelimited,
            Self::Group => WireType::StartGroup,
        }
    }

    /// Returns true if this field type supports packed encoding (numeric types, bools, enums).
    pub fn is_packable(&self) -> bool {
        matches!(
            self,
            Self::Double
                | Self::Float
                | Self::Int64
                | Self::Uint64
                | Self::Int32
                | Self::Fixed64
                | Self::Fixed32
                | Self::Bool
                | Self::Uint32
                | Self::Sfixed32
                | Self::Sfixed64
                | Self::Sint32
                | Self::Sint64
                | Self::Enum
        )
    }

    /// Name as it appears in .proto files.
    pub fn proto_name(&self) -> &'static str {
        match self {
            Self::Double => "double",
            Self::Float => "float",
            Self::Int64 => "int64",
            Self::Uint64 => "uint64",
            Self::Int32 => "int32",
            Self::Fixed64 => "fixed64",
            Self::Fixed32 => "fixed32",
            Self::Bool => "bool",
            Self::String => "string",
            Self::Group => "group",
            Self::Message => "message",
            Self::Bytes => "bytes",
            Self::Uint32 => "uint32",
            Self::Enum => "enum",
            Self::Sfixed32 => "sfixed32",
            Self::Sfixed64 => "sfixed64",
            Self::Sint32 => "sint32",
            Self::Sint64 => "sint64",
        }
    }

    /// Parse a scalar type name from .proto source. Returns None for message/enum/group.
    pub fn from_proto_name(name: &str) -> Option<Self> {
        match name {
            "double" => Some(Self::Double),
            "float" => Some(Self::Float),
            "int64" => Some(Self::Int64),
            "uint64" => Some(Self::Uint64),
            "int32" => Some(Self::Int32),
            "fixed64" => Some(Self::Fixed64),
            "fixed32" => Some(Self::Fixed32),
            "bool" => Some(Self::Bool),
            "string" => Some(Self::String),
            "bytes" => Some(Self::Bytes),
            "uint32" => Some(Self::Uint32),
            "sfixed32" => Some(Self::Sfixed32),
            "sfixed64" => Some(Self::Sfixed64),
            "sint32" => Some(Self::Sint32),
            "sint64" => Some(Self::Sint64),
            _ => None,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[repr(i32)]
pub enum WireType {
    Varint = 0,
    Fixed64 = 1,
    LengthDelimited = 2,
    StartGroup = 3,
    EndGroup = 4,
    Fixed32 = 5,
}

impl WireType {
    #[inline]
    pub fn from_u32(v: u32) -> Option<Self> {
        match v {
            0 => Some(Self::Varint),
            1 => Some(Self::Fixed64),
            2 => Some(Self::LengthDelimited),
            3 => Some(Self::StartGroup),
            4 => Some(Self::EndGroup),
            5 => Some(Self::Fixed32),
            _ => None,
        }
    }

    /// Size in bytes for fixed-size wire types. None for variable-size.
    pub fn fixed_size(&self) -> Option<usize> {
        match self {
            Self::Fixed64 => Some(8),
            Self::Fixed32 => Some(4),
            _ => None,
        }
    }
}

impl FileDescriptorProto {
    pub fn syntax_enum(&self) -> Syntax {
        match self.syntax.as_deref() {
            Some("proto3") => Syntax::Proto3,
            Some("proto2") | None => Syntax::Proto2,
            Some(other) => Syntax::Unknown(other.to_string()),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Syntax {
    Proto2,
    Proto3,
    Unknown(String),
}

descriptor_message! {
    "google.protobuf.FileDescriptorSet" => pub struct FileDescriptorSet {
        file: repeated FileDescriptorProto = 1,
    }
}

descriptor_message! {
    "google.protobuf.FileDescriptorProto" => pub struct FileDescriptorProto {
        name: optional String = 1,
        package: optional String = 2,
        dependency: repeated String = 3,
        message_type: repeated DescriptorProto = 4,
        enum_type: repeated EnumDescriptorProto = 5,
        service: repeated ServiceDescriptorProto = 6,
        extension: repeated FieldDescriptorProto = 7,
        options: optional FileOptions = 8,
        source_code_info: optional SourceCodeInfo = 9,
        public_dependency: repeated i32 = 10,
        weak_dependency: repeated i32 = 11,
        syntax: optional String = 12,
        edition: optional Edition = 14,
        option_dependency: repeated String = 15,
    }
}

descriptor_message! {
    "google.protobuf.DescriptorProto.ExtensionRange" => pub struct ExtensionRange {
        start: optional i32 = 1,
        end: optional i32 = 2,
        options: optional ExtensionRangeOptions = 3,
    }
}

descriptor_message! {
    "google.protobuf.DescriptorProto.ReservedRange" => pub struct ReservedRange {
        start: optional i32 = 1,
        end: optional i32 = 2,
    }
}

descriptor_message! {
    "google.protobuf.DescriptorProto" => pub struct DescriptorProto {
        name: optional String = 1,
        field: repeated FieldDescriptorProto = 2,
        nested_type: repeated DescriptorProto = 3,
        enum_type: repeated EnumDescriptorProto = 4,
        extension_range: repeated ExtensionRange = 5,
        extension: repeated FieldDescriptorProto = 6,
        options: optional MessageOptions = 7,
        oneof_decl: repeated OneofDescriptorProto = 8,
        reserved_range: repeated ReservedRange = 9,
        reserved_name: repeated String = 10,
        visibility: optional Visibility = 11,
    }
}

descriptor_message! {
    "google.protobuf.ExtensionRangeOptions.Declaration" => pub struct ExtensionDeclaration {
        number: optional i32 = 1,
        full_name: optional String = 2,
        r#type: optional String = 3,
        reserved: optional bool = 5,
        repeated: optional bool = 6,
    }
}

descriptor_message! {
    "google.protobuf.ExtensionRangeOptions" => pub struct ExtensionRangeOptions {
        declaration: repeated ExtensionDeclaration = 2,
        verification: optional VerificationState = 3,
        features: optional FeatureSet = 50,
        uninterpreted_option: repeated UninterpretedOption = 999,
    }
}

descriptor_message! {
    "google.protobuf.FieldDescriptorProto" => pub struct FieldDescriptorProto {
        name: optional String = 1,
        extendee: optional String = 2,
        number: optional i32 = 3,
        label: optional FieldLabel = 4,
        r#type: optional FieldType = 5,
        type_name: optional String = 6,
        default_value: optional String = 7,
        options: optional FieldOptions = 8,
        oneof_index: optional i32 = 9,
        json_name: optional String = 10,
        proto3_optional: optional bool = 17,
    }
}

descriptor_message! {
    "google.protobuf.OneofDescriptorProto" => pub struct OneofDescriptorProto {
        name: optional String = 1,
        options: optional OneofOptions = 2,
    }
}

descriptor_message! {
    "google.protobuf.EnumDescriptorProto.EnumReservedRange" => pub struct EnumReservedRange {
        start: optional i32 = 1,
        end: optional i32 = 2,
    }
}

descriptor_message! {
    "google.protobuf.EnumDescriptorProto" => pub struct EnumDescriptorProto {
        name: optional String = 1,
        value: repeated EnumValueDescriptorProto = 2,
        options: optional EnumOptions = 3,
        reserved_range: repeated EnumReservedRange = 4,
        reserved_name: repeated String = 5,
        visibility: optional Visibility = 6,
    }
}

descriptor_message! {
    "google.protobuf.EnumValueDescriptorProto" => pub struct EnumValueDescriptorProto {
        name: optional String = 1,
        number: optional i32 = 2,
        options: optional EnumValueOptions = 3,
    }
}

descriptor_message! {
    "google.protobuf.ServiceDescriptorProto" => pub struct ServiceDescriptorProto {
        name: optional String = 1,
        method: repeated MethodDescriptorProto = 2,
        options: optional ServiceOptions = 3,
    }
}

descriptor_message! {
    "google.protobuf.MethodDescriptorProto" => pub struct MethodDescriptorProto {
        name: optional String = 1,
        input_type: optional String = 2,
        output_type: optional String = 3,
        options: optional MethodOptions = 4,
        client_streaming: optional bool = 5,
        server_streaming: optional bool = 6,
    }
}

descriptor_message! {
    "google.protobuf.FileOptions" => pub struct FileOptions {
        java_package: optional String = 1,
        java_outer_classname: optional String = 8,
        optimize_for: optional OptimizeMode = 9,
        java_multiple_files: optional bool = 10,
        go_package: optional String = 11,
        cc_generic_services: optional bool = 16,
        java_generic_services: optional bool = 17,
        py_generic_services: optional bool = 18,
        java_generate_equals_and_hash: optional bool = 20,
        deprecated: optional bool = 23,
        java_string_check_utf8: optional bool = 27,
        cc_enable_arenas: optional bool = 31,
        objc_class_prefix: optional String = 36,
        csharp_namespace: optional String = 37,
        swift_prefix: optional String = 39,
        php_class_prefix: optional String = 40,
        php_namespace: optional String = 41,
        php_metadata_namespace: optional String = 44,
        ruby_package: optional String = 45,
        features: optional FeatureSet = 50,
        uninterpreted_option: repeated UninterpretedOption = 999,
    }
}

descriptor_message! {
    "google.protobuf.MessageOptions" => pub struct MessageOptions {
        message_set_wire_format: optional bool = 1,
        no_standard_descriptor_accessor: optional bool = 2,
        deprecated: optional bool = 3,
        map_entry: optional bool = 7,
        deprecated_legacy_json_field_conflicts: optional bool = 11,
        features: optional FeatureSet = 12,
        uninterpreted_option: repeated UninterpretedOption = 999,
    }
}

descriptor_message! {
    "google.protobuf.FieldOptions.EditionDefault" => pub struct EditionDefault {
        value: optional String = 2,
        edition: optional Edition = 3,
    }
}

descriptor_message! {
    "google.protobuf.FieldOptions.FeatureSupport" => pub struct FeatureSupport {
        edition_introduced: optional Edition = 1,
        edition_deprecated: optional Edition = 2,
        deprecation_warning: optional String = 3,
        edition_removed: optional Edition = 4,
        removal_error: optional String = 5,
    }
}

descriptor_message! {
    "google.protobuf.FieldOptions" => pub struct FieldOptions {
        ctype: optional FieldCType = 1,
        packed: optional bool = 2,
        deprecated: optional bool = 3,
        lazy: optional bool = 5,
        jstype: optional FieldJsType = 6,
        weak: optional bool = 10,
        unverified_lazy: optional bool = 15,
        debug_redact: optional bool = 16,
        retention: optional OptionRetention = 17,
        targets: repeated OptionTargetType = 19,
        edition_defaults: repeated EditionDefault = 20,
        features: optional FeatureSet = 21,
        feature_support: optional FeatureSupport = 22,
        uninterpreted_option: repeated UninterpretedOption = 999,
    }
}

descriptor_message! {
    "google.protobuf.OneofOptions" => pub struct OneofOptions {
        features: optional FeatureSet = 1,
        uninterpreted_option: repeated UninterpretedOption = 999,
    }
}

descriptor_message! {
    "google.protobuf.EnumOptions" => pub struct EnumOptions {
        allow_alias: optional bool = 2,
        deprecated: optional bool = 3,
        deprecated_legacy_json_field_conflicts: optional bool = 6,
        features: optional FeatureSet = 7,
        uninterpreted_option: repeated UninterpretedOption = 999,
    }
}

descriptor_message! {
    "google.protobuf.EnumValueOptions" => pub struct EnumValueOptions {
        deprecated: optional bool = 1,
        features: optional FeatureSet = 2,
        debug_redact: optional bool = 3,
        feature_support: optional FeatureSupport = 4,
        uninterpreted_option: repeated UninterpretedOption = 999,
    }
}

descriptor_message! {
    "google.protobuf.ServiceOptions" => pub struct ServiceOptions {
        deprecated: optional bool = 33,
        features: optional FeatureSet = 34,
        uninterpreted_option: repeated UninterpretedOption = 999,
    }
}

descriptor_message! {
    "google.protobuf.MethodOptions" => pub struct MethodOptions {
        deprecated: optional bool = 33,
        idempotency_level: optional IdempotencyLevel = 34,
        features: optional FeatureSet = 35,
        uninterpreted_option: repeated UninterpretedOption = 999,
    }
}

descriptor_message! {
    "google.protobuf.UninterpretedOption.NamePart" => pub struct NamePart {
        name_part: optional String = 1,
        is_extension: required bool = 2,
    }
}

descriptor_message! {
    "google.protobuf.UninterpretedOption" => pub struct UninterpretedOption {
        name: repeated NamePart = 2,
        identifier_value: optional String = 3,
        positive_int_value: optional u64 = 4,
        negative_int_value: optional i64 = 5,
        double_value: optional f64 = 6,
        string_value: optional Vec<u8> = 7,
        aggregate_value: optional String = 8,
    }
}

descriptor_message! {
    "google.protobuf.FeatureSet" => pub struct FeatureSet {
        field_presence: optional FieldPresence = 1,
        enum_type: optional EnumType = 2,
        repeated_field_encoding: optional RepeatedFieldEncoding = 3,
        utf8_validation: optional Utf8Validation = 4,
        message_encoding: optional MessageEncoding = 5,
        json_format: optional JsonFormat = 6,
        enforce_naming_style: optional EnforceNamingStyle = 7,
        default_symbol_visibility: optional DefaultSymbolVisibility = 8,
        enforce_proto_limits: optional EnforceProtoLimits = 9,
    }
}

descriptor_message! {
    "google.protobuf.FeatureSetDefaults.FeatureSetEditionDefault" => pub struct FeatureSetEditionDefault {
        edition: optional Edition = 3,
        overridable_features: optional FeatureSet = 4,
        fixed_features: optional FeatureSet = 5,
    }
}

descriptor_message! {
    "google.protobuf.FeatureSetDefaults" => pub struct FeatureSetDefaults {
        defaults: repeated FeatureSetEditionDefault = 1,
        minimum_edition: optional Edition = 4,
        maximum_edition: optional Edition = 5,
    }
}

descriptor_message! {
    "google.protobuf.SourceCodeInfo.Location" => pub struct SourceLocation {
        path: packed i32 = 1,
        span: packed i32 = 2,
        leading_comments: optional String = 3,
        trailing_comments: optional String = 4,
        leading_detached_comments: repeated String = 6,
    }
}

descriptor_message! {
    "google.protobuf.SourceCodeInfo" => pub struct SourceCodeInfo {
        location: repeated SourceLocation = 1,
    }
}

descriptor_message! {
    "google.protobuf.GeneratedCodeInfo.Annotation" => pub struct GeneratedCodeAnnotation {
        path: packed i32 = 1,
        source_file: optional String = 2,
        begin: optional i32 = 3,
        end: optional i32 = 4,
        semantic: optional AnnotationSemantic = 5,
    }
}

descriptor_message! {
    "google.protobuf.GeneratedCodeInfo" => pub struct GeneratedCodeInfo {
        annotation: repeated GeneratedCodeAnnotation = 1,
    }
}
