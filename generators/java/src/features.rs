//! Features that only concern Java, `(pb.java)`.

use protoc_rs_analyzer::pool::{DescriptorPool, Element, EnumId, FieldId, FileId};
use protoc_rs_generator::LanguageFeatures;
use protoc_rs_schema::{FeatureSet, FieldType, UnknownFieldSet, UnknownValue, Utf8Validation};
use std::sync::OnceLock;

const EXTENSION_NUMBER: u32 = 1001;

/// Fields of `pb.JavaFeatures`.
const LEGACY_CLOSED_ENUM: u32 = 1;
const UTF8_VALIDATION: u32 = 2;
const LARGE_ENUM: u32 = 3;
const USE_OLD_OUTER_CLASSNAME_DEFAULT: u32 = 4;
const NEST_IN_FILE_CLASS: u32 = 5;

/// The value `VERIFY` of `utf8_validation`.
const VERIFY: i32 = 2;
/// Values of `nest_in_file_class`.
const YES: i32 = 2;
const LEGACY: i32 = 3;

fn get(pool: &DescriptorPool, file: FileId, element: Element, feature: u32) -> i32 {
    static FEATURES: OnceLock<LanguageFeatures> = OnceLock::new();
    let features = FEATURES.get_or_init(|| LanguageFeatures::new("pb.java"));
    features.get(pool, file, element, feature)
}

/// Whether a field accepts numbers that its enum does not have.
pub fn supports_unknown_enum_values(pool: &DescriptorPool, id: FieldId) -> bool {
    let field = &pool[id];
    let is_open = field.enum_type.is_some_and(|id| !pool[id].is_closed());
    is_open && get(pool, field.file, Element::Field(id), LEGACY_CLOSED_ENUM) == 0
}

/// Whether a string field has to check that its text is UTF-8.
pub fn checks_utf8(pool: &DescriptorPool, id: FieldId) -> bool {
    let field = &pool[id];
    let options = &pool[field.file].settings.options;
    let is_set_in_file = options
        .as_ref()
        .is_some_and(|options| options.java_string_check_utf8 == Some(true));
    field.kind() == FieldType::String
        && (is_set_in_file
            || field.settings.features.utf8_validation == Some(Utf8Validation::Verify)
            || get(pool, field.file, Element::Field(id), UTF8_VALIDATION) == VERIFY)
}

/// Whether an enum may have more values than fit into a Java enum.
pub fn is_large_enum(pool: &DescriptorPool, id: EnumId) -> bool {
    get(pool, pool[id].file, Element::Enum(id), LARGE_ENUM) != 0
}

/// Whether the default name of the file's class follows the rules from before
/// edition 2024.
pub fn uses_old_outer_classname(pool: &DescriptorPool, file: FileId) -> bool {
    let feature = USE_OLD_OUTER_CLASSNAME_DEFAULT;
    get(pool, file, Element::File(file), feature) != 0
}

/// Whether the class of a type or service is nested in the class of its file.
/// The types in a message count like the message itself.
pub fn is_nested_in_file_class(pool: &DescriptorPool, file: FileId, element: Element) -> bool {
    match get(pool, file, element, NEST_IN_FILE_CLASS) {
        LEGACY => {
            let options = pool[file].settings.options.as_ref();
            !options.is_some_and(|options| options.java_multiple_files == Some(true))
        }
        value => value == YES,
    }
}

/// Refuses `nest_in_file_class` on types in messages.
pub fn check_nesting_feature(pool: &DescriptorPool, element: Element) -> Result<(), String> {
    let (full_name, containing_type, own_features) = match element {
        Element::Message(id) => {
            let node = &pool[id];
            let own_features = &node.settings.own_features;
            (&node.full_name, node.containing_type, own_features)
        }
        Element::Enum(id) => {
            let node = &pool[id];
            let own_features = &node.settings.own_features;
            (&node.full_name, node.containing_type, own_features)
        }
        _ => return Ok(()),
    };
    if containing_type.is_some() && own_features.as_ref().is_some_and(sets_nesting) {
        return Err(format!(
            "Feature pb.java.nest_in_file_class only applies to top-level types and is not \
             allowed to be set on the nested type: {full_name}"
        ));
    }
    Ok(())
}

fn sets_nesting(features: &FeatureSet) -> bool {
    features.unknown_fields.fields.iter().any(|field| {
        let UnknownValue::LengthDelimited(bytes) = &field.value else {
            return false;
        };
        let parsed = UnknownFieldSet::from_bytes(bytes).unwrap_or_default();
        field.number == EXTENSION_NUMBER
            && parsed.fields.iter().any(|f| f.number == NEST_IN_FILE_CLASS)
    })
}
