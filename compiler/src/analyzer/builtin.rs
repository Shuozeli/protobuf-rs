//! What this program knows about options and features without reading any
//! user file: the embedded copies of `descriptor.proto` and of the feature
//! files that belong to `protoc`.

use crate::schema::wire::DescriptorMessage;
use crate::schema::{FeatureSetDefaults, FileDescriptorProto, UnknownFieldSet, UnknownValue};
use std::sync::{Arc, OnceLock};

use crate::analyzer::builder::{BuildConfig, PoolBuilder};
use crate::analyzer::dynamic::DynamicMessage;
use crate::analyzer::features::{self, MAXIMUM_EDITION, MINIMUM_EDITION};
use crate::analyzer::pool::DescriptorPool;
use crate::analyzer::problem::{FileDatabase, Problem};
use crate::analyzer::well_known;

const FILES: [&str; 6] = [
    "google/protobuf/descriptor.proto",
    "google/protobuf/cpp_features.proto",
    "google/protobuf/java_features.proto",
    "google/protobuf/c_sharp_features.proto",
    "google/protobuf/cpp_file_options.proto",
    "google/protobuf/json_enumvalue_options.proto",
];

/// Extensions of `FeatureSet` that `protoc` has defaults for.
const FEATURE_EXTENSIONS: [&str; 3] = ["pb.cpp", "pb.java", "pb.csharp"];

const CPP_FEATURES_NUMBER: u32 = 1000;
const LEGACY_CLOSED_ENUM_NUMBER: u32 = 1;
const STRING_TYPE_NUMBER: u32 = 2;
const STRING_TYPE_CORD: u64 = 2;
const ENUM_VALUE_JSON_NUMBER: u32 = 998;
const JSON_STRING_NUMBER: u32 = 1;

struct EmbeddedFiles;

impl FileDatabase for EmbeddedFiles {
    fn find_file(&mut self, name: &str, _report_missing: bool) -> Option<FileDescriptorProto> {
        let source = well_known::source(name)?;
        let parsed = crate::parser::parse_file(source.as_bytes());
        let mut file = parsed.file;
        file.name = Some(name.to_string());
        Some(file)
    }

    fn report(&mut self, problem: Problem) {
        unreachable!("embedded files are valid, but: {problem:?}");
    }
}

/// Descriptors of the embedded files.
pub fn pool() -> &'static DescriptorPool {
    static POOL: OnceLock<DescriptorPool> = OnceLock::new();
    POOL.get_or_init(|| {
        let mut files = EmbeddedFiles;
        let config = BuildConfig {
            use_builtin_descriptors: false,
            ..Default::default()
        };
        let mut builder = PoolBuilder::new(&mut files, config);
        for name in FILES {
            builder.find_file(name);
        }
        builder.into_pool()
    })
}

/// Defaults of all features `protoc` knows.
pub(crate) fn feature_defaults() -> Arc<FeatureSetDefaults> {
    static DEFAULTS: OnceLock<Arc<FeatureSetDefaults>> = OnceLock::new();
    let defaults = DEFAULTS.get_or_init(|| {
        let pool = pool();
        let extensions: Vec<_> = FEATURE_EXTENSIONS
            .iter()
            .filter_map(|name| pool.find_extension(name))
            .collect();
        let compiled =
            features::compile_defaults(pool, &extensions, MINIMUM_EDITION, MAXIMUM_EDITION);
        match compiled {
            Ok(defaults) => Arc::new(defaults),
            Err(message) => unreachable!("embedded features are valid, but: {message}"),
        }
    });
    defaults.clone()
}

/// Merges and sorts the extensions that `protoc` knows. They are written in
/// field-number order, before unknown fields.
pub(crate) fn with_known_extensions<O: DescriptorMessage>(options: O) -> O {
    let pool = pool();
    let normalized = pool
        .find_message(O::FULL_NAME)
        .and_then(|id| DynamicMessage::from_bytes(pool, id, &options.to_bytes()).ok())
        .and_then(|message| O::from_bytes(&message.to_bytes(pool)).ok());
    normalized.unwrap_or(options)
}

/// The last value of a field inside the message with number `outer`.
fn nested_value(fields: &UnknownFieldSet, outer: u32, inner: u32) -> Option<UnknownValue> {
    let mut found = None;
    for field in fields.fields.iter().filter(|field| field.number == outer) {
        let UnknownValue::LengthDelimited(bytes) = &field.value else {
            continue;
        };
        let nested = UnknownFieldSet::from_bytes(bytes).unwrap_or_default();
        let value = nested
            .fields
            .into_iter()
            .rfind(|field| field.number == inner);
        found = value.map(|field| field.value).or(found);
    }
    found
}

/// Value of `features.(pb.cpp).legacy_closed_enum`.
pub(crate) fn cpp_legacy_closed_enum(features: &UnknownFieldSet) -> bool {
    let value = nested_value(features, CPP_FEATURES_NUMBER, LEGACY_CLOSED_ENUM_NUMBER);
    matches!(value, Some(UnknownValue::Varint(1..)))
}

/// Sets `features.(pb.cpp).string_type = CORD` unless there is a string type.
pub(crate) fn infer_cpp_cord(features: &mut UnknownFieldSet) {
    if nested_value(features, CPP_FEATURES_NUMBER, STRING_TYPE_NUMBER).is_none() {
        let mut cpp = UnknownFieldSet::default();
        cpp.push(STRING_TYPE_NUMBER, UnknownValue::Varint(STRING_TYPE_CORD));
        let value = UnknownValue::LengthDelimited(cpp.to_bytes());
        features.push(CPP_FEATURES_NUMBER, value);
    }
}

/// The option `(pb.enumvalue.json)` of an enum value.
pub(crate) struct EnumValueJson {
    pub(crate) string: Option<String>,
}

pub(crate) fn enum_value_json(options: &UnknownFieldSet) -> Option<EnumValueJson> {
    let mut fields = options.fields.iter();
    fields.find(|field| field.number == ENUM_VALUE_JSON_NUMBER)?;
    let string = match nested_value(options, ENUM_VALUE_JSON_NUMBER, JSON_STRING_NUMBER) {
        Some(UnknownValue::LengthDelimited(bytes)) => {
            Some(String::from_utf8_lossy(&bytes).into_owned())
        }
        _ => None,
    };
    Some(EnumValueJson { string })
}
