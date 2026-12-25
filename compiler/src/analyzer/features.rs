//! Language features: their defaults per edition, inheritance, and the
//! editions they may be used in.

use crate::schema::wire::DescriptorMessage;
use crate::schema::*;
use std::collections::BTreeSet;
use std::sync::Arc;

use crate::analyzer::builtin;
use crate::analyzer::dynamic::{DynamicMessage, Value};
use crate::analyzer::pool::*;
use crate::analyzer::problem::Severity;

/// Editions `protoc` accepts, besides `UNSTABLE`.
pub const MINIMUM_EDITION: Edition = Edition::PROTO2;
pub const MAXIMUM_EDITION: Edition = Edition::V2026;

/// Defaults of the features in `descriptor.proto`, for reading the embedded
/// files that all other defaults are compiled from.
pub(crate) fn core_defaults() -> Arc<FeatureSetDefaults> {
    let legacy = FeatureSet {
        field_presence: Some(FieldPresence::Explicit),
        enum_type: Some(EnumType::Closed),
        repeated_field_encoding: Some(RepeatedFieldEncoding::Expanded),
        utf8_validation: Some(Utf8Validation::None),
        message_encoding: Some(MessageEncoding::LengthPrefixed),
        json_format: Some(JsonFormat::LegacyBestEffort),
        enforce_naming_style: Some(EnforceNamingStyle::StyleLegacy),
        default_symbol_visibility: Some(DefaultSymbolVisibility::ExportAll),
        enforce_proto_limits: Some(EnforceProtoLimits::LegacyNoExplicitLimits),
        ..Default::default()
    };
    let proto3 = FeatureSet {
        field_presence: Some(FieldPresence::Implicit),
        enum_type: Some(EnumType::Open),
        repeated_field_encoding: Some(RepeatedFieldEncoding::Packed),
        utf8_validation: Some(Utf8Validation::Verify),
        json_format: Some(JsonFormat::Allow),
        ..legacy.clone()
    };
    let v2023 = FeatureSet {
        field_presence: Some(FieldPresence::Explicit),
        ..proto3.clone()
    };
    let v2024 = FeatureSet {
        enforce_naming_style: Some(EnforceNamingStyle::Style2024),
        default_symbol_visibility: Some(DefaultSymbolVisibility::ExportTopLevel),
        ..v2023.clone()
    };
    let v2026 = FeatureSet {
        enforce_naming_style: Some(EnforceNamingStyle::Style2026),
        default_symbol_visibility: Some(DefaultSymbolVisibility::Strict),
        enforce_proto_limits: Some(EnforceProtoLimits::ProtoLimits2026),
        ..v2024.clone()
    };
    let editions = [
        (Edition::LEGACY, legacy),
        (Edition::PROTO3, proto3),
        (Edition::V2023, v2023),
        (Edition::V2024, v2024),
        (Edition::V2026, v2026),
    ];
    let defaults = editions.map(|(edition, features)| FeatureSetEditionDefault {
        edition: Some(edition),
        overridable_features: Some(features),
        ..Default::default()
    });
    Arc::new(FeatureSetDefaults {
        defaults: defaults.into(),
        minimum_edition: Some(MINIMUM_EDITION),
        maximum_edition: Some(MAXIMUM_EDITION),
        ..Default::default()
    })
}

/// Applies the values set in `child` on top of `parent`.
fn merge(parent: &FeatureSet, child: &FeatureSet) -> FeatureSet {
    let mut merged = FeatureSet::default();
    for features in [parent, child] {
        let bytes = features.to_bytes();
        // Bytes written by the codec can always be read by it.
        merged.merge_bytes(&bytes).unwrap_or_default();
    }
    merged
}

fn check_complete(features: &FeatureSet) -> Result<(), String> {
    fn number<T: Into<i32> + Copy>(value: Option<T>) -> i32 {
        value.map_or(0, Into::into)
    }
    let values = [
        (
            "field_presence",
            "FIELD_PRESENCE",
            number(features.field_presence),
        ),
        ("enum_type", "ENUM_TYPE", number(features.enum_type)),
        (
            "repeated_field_encoding",
            "REPEATED_FIELD_ENCODING",
            number(features.repeated_field_encoding),
        ),
        (
            "utf8_validation",
            "UTF8_VALIDATION",
            number(features.utf8_validation),
        ),
        (
            "message_encoding",
            "MESSAGE_ENCODING",
            number(features.message_encoding),
        ),
        ("json_format", "JSON_FORMAT", number(features.json_format)),
        (
            "enforce_naming_style",
            "ENFORCE_NAMING_STYLE",
            number(features.enforce_naming_style),
        ),
        (
            "default_symbol_visibility",
            "VisibilityFeature::DEFAULT_SYMBOL_VISIBILITY",
            number(features.default_symbol_visibility),
        ),
        (
            "enforce_proto_limits",
            "ProtoLimitsFeature::PROTO_LIMITS",
            number(features.enforce_proto_limits),
        ),
    ];
    match values.iter().find(|(_, _, number)| *number == 0) {
        Some((field, name, _)) => Err(format!(
            "Feature field `{field}` must resolve to a known value, found {name}_UNKNOWN"
        )),
        None => Ok(()),
    }
}

/// Computes the features of the elements of one file.
pub struct FeatureResolver {
    /// Features of a file that sets none.
    pub defaults: Arc<FeatureSet>,
    use_builtin_descriptors: bool,
}

impl FeatureResolver {
    pub fn new(
        edition: Edition,
        defaults: &FeatureSetDefaults,
        use_builtin_descriptors: bool,
    ) -> Result<Self, String> {
        let minimum = defaults.minimum_edition.unwrap_or_default();
        let maximum = defaults.maximum_edition.unwrap_or_default();
        if edition < minimum {
            return Err(format!(
                "Edition {edition} is earlier than the minimum supported edition {minimum}"
            ));
        }
        if maximum < edition && edition != Edition::UNSTABLE {
            return Err(format!(
                "Edition {edition} is later than the maximum supported edition {maximum}"
            ));
        }
        let mut previous = Edition::UNKNOWN;
        for default in &defaults.defaults {
            let edition = default.edition.unwrap_or_default();
            if edition == Edition::UNKNOWN {
                return Err(format!("Invalid edition {edition} specified."));
            }
            if previous != Edition::UNKNOWN && edition <= previous {
                return Err(format!(
                    "Feature set defaults are not strictly increasing.  Edition {previous} is \
                     greater than or equal to edition {edition}."
                ));
            }
            check_complete(&edition_features(default))?;
            previous = edition;
        }
        let mut features = features_of_edition(edition, defaults)?;
        if use_builtin_descriptors {
            features = builtin::with_known_extensions(features);
        }
        Ok(Self {
            defaults: Arc::new(features),
            use_builtin_descriptors,
        })
    }

    pub fn merge(&self, parent: &FeatureSet, child: &FeatureSet) -> Result<FeatureSet, String> {
        if self.use_builtin_descriptors {
            return merge_features(parent, child);
        }
        let merged = merge(parent, child);
        check_complete(&merged)?;
        Ok(merged)
    }
}

/// Features of an element with the features `child` in an element with the
/// complete features `parent`.
pub fn merge_features(parent: &FeatureSet, child: &FeatureSet) -> Result<FeatureSet, String> {
    let mut merged = merge(parent, child);
    if !child.unknown_fields.is_empty() {
        merged = builtin::with_known_extensions(merged);
    }
    check_complete(&merged)?;
    Ok(merged)
}

/// The features that files of an edition have by default.
pub fn features_of_edition(
    edition: Edition,
    defaults: &FeatureSetDefaults,
) -> Result<FeatureSet, String> {
    let applies = |d: &&FeatureSetEditionDefault| d.edition.unwrap_or_default() <= edition;
    let default = defaults.defaults.iter().rev().find(applies);
    let default = default.ok_or_else(|| format!("No valid default found for edition {edition}"))?;
    Ok(edition_features(default))
}

fn edition_features(default: &FeatureSetEditionDefault) -> FeatureSet {
    let fixed = default.fixed_features.clone().unwrap_or_default();
    match &default.overridable_features {
        Some(overridable) => merge(&fixed, overridable),
        None => fixed,
    }
}

fn field_options(pool: &DescriptorPool, field: FieldId) -> FieldOptions {
    pool[field].settings.options.clone().unwrap_or_default()
}

/// Computes the defaults of the core features and the given extensions of
/// `google.protobuf.FeatureSet` for every edition they change in.
pub fn compile_defaults(
    pool: &DescriptorPool,
    extensions: &[FieldId],
    minimum: Edition,
    maximum: Edition,
) -> Result<FeatureSetDefaults, String> {
    if minimum > maximum {
        return Err(format!(
            "Invalid edition range, edition {minimum} is newer than edition {maximum}"
        ));
    }
    let feature_set = pool
        .find_message(FeatureSet::FULL_NAME)
        .ok_or("Unable to find definition of google.protobuf.FeatureSet in descriptor pool.")?;
    let mut messages = vec![feature_set];
    validate_features_message(pool, feature_set)?;
    for extension in extensions {
        let message = validate_extension(pool, feature_set, *extension)?;
        validate_features_message(pool, message)?;
        messages.push(message);
    }

    let mut editions = BTreeSet::new();
    for field in messages.iter().flat_map(|m| &pool[*m].fields) {
        let options = field_options(pool, *field);
        let support = options.feature_support.unwrap_or_default();
        editions.insert(support.edition_introduced.unwrap_or_default());
        editions.extend(support.edition_removed);
        let defaults = options.edition_defaults.iter();
        editions.extend(defaults.map(|d| d.edition.unwrap_or_default()));
    }
    editions.retain(|edition| *edition <= maximum || *edition == Edition::UNSTABLE);
    let oldest = editions.first().copied().unwrap_or_default();
    if oldest != Edition::LEGACY {
        return Err(format!("Minimum edition {oldest} is not EDITION_LEGACY"));
    }
    if oldest > minimum {
        return Err(format!(
            "Minimum edition {minimum} is earlier than the oldest valid edition {oldest}"
        ));
    }

    let mut defaults = Vec::new();
    for edition in editions {
        let mut fixed = DynamicMessage::new(feature_set);
        let mut overridable = DynamicMessage::new(feature_set);
        fill_defaults(pool, edition, &mut fixed, &mut overridable)?;
        for extension in extensions {
            fill_defaults(
                pool,
                edition,
                fixed.message_slot(pool, *extension),
                overridable.message_slot(pool, *extension),
            )?;
        }
        let typed = |message: &DynamicMessage| FeatureSet::from_bytes(&message.to_bytes(pool)).ok();
        defaults.push(FeatureSetEditionDefault {
            edition: Some(edition),
            overridable_features: typed(&overridable),
            fixed_features: typed(&fixed),
            ..Default::default()
        });
    }
    Ok(FeatureSetDefaults {
        defaults,
        minimum_edition: Some(minimum),
        maximum_edition: Some(maximum),
        ..Default::default()
    })
}

fn validate_extension(
    pool: &DescriptorPool,
    feature_set: MessageId,
    extension: FieldId,
) -> Result<MessageId, String> {
    let field = &pool[extension];
    let name = &field.full_name;
    if field.containing_type != Some(feature_set) {
        return Err(format!(
            "Extension {name} is not an extension of {}.",
            pool[feature_set].full_name
        ));
    }
    let Some(message) = field.message_type else {
        return Err(format!(
            "FeatureSet extension {name} is not of message type.  Feature extensions should \
             always use messages to allow for evolution."
        ));
    };
    if field.is_repeated() {
        return Err(format!(
            "Only singular features extensions are supported.  Found repeated extension {name}"
        ));
    }
    let node = &pool[message];
    if !node.extensions.is_empty() || !node.extension_ranges.is_empty() {
        return Err(format!(
            "Nested extensions in feature extension {name} are not supported."
        ));
    }
    Ok(message)
}

fn validate_features_message(pool: &DescriptorPool, message: MessageId) -> Result<(), String> {
    let node = &pool[message];
    if !node.oneofs.is_empty() {
        return Err(format!(
            "Type {} contains unsupported oneof feature fields.",
            node.full_name
        ));
    }
    for id in &node.fields {
        let field = &pool[*id];
        let options = field_options(pool, *id);
        let problem = if field.is_required() {
            Some("is an unsupported required field.")
        } else if field.is_repeated() {
            Some("is an unsupported repeated field.")
        } else if !matches!(field.kind(), FieldType::Enum | FieldType::Bool) {
            Some("is not an enum or boolean.")
        } else if options.targets.is_empty() {
            Some("has no target specified.")
        } else if !(options.edition_defaults.iter()).any(|d| d.edition == Some(Edition::LEGACY)) {
            Some("has no default specified for EDITION_LEGACY, before it was introduced.")
        } else {
            None
        };
        let error = problem
            .map(str::to_string)
            .or_else(|| check_default_editions(&options));
        if let Some(error) = error {
            return Err(format!("Feature field {} {error}", field.full_name));
        }
    }
    Ok(())
}

fn check_default_editions(options: &FieldOptions) -> Option<String> {
    let Some(support) = &options.feature_support else {
        return Some("has no feature support specified.".to_string());
    };
    let Some(introduced) = support.edition_introduced else {
        return Some("does not specify the edition it was introduced in.".to_string());
    };
    let editions = options
        .edition_defaults
        .iter()
        .map(|d| d.edition.unwrap_or_default());
    for edition in editions.filter(|edition| !edition.is_legacy()) {
        if edition < introduced {
            return Some(format!(
                "has a default specified for edition {edition}, before it was introduced."
            ));
        }
        if support
            .edition_removed
            .is_some_and(|removed| edition > removed)
        {
            return Some(format!(
                "has a default specified for edition {edition}, after it was removed."
            ));
        }
    }
    None
}

/// Sets every feature to its default. Features that cannot be changed in the
/// edition go to `fixed`.
fn fill_defaults(
    pool: &DescriptorPool,
    edition: Edition,
    fixed: &mut DynamicMessage,
    overridable: &mut DynamicMessage,
) -> Result<(), String> {
    for id in &pool[fixed.message_type].fields {
        let options = field_options(pool, *id);
        let support = options.feature_support.unwrap_or_default();
        let is_fixed = support.edition_introduced.is_some_and(|e| edition < e)
            || support.edition_removed.is_some_and(|e| edition >= e);
        let name = &pool[*id].full_name;
        let applicable = options.edition_defaults.iter();
        let applicable = applicable.filter(|d| d.edition.unwrap_or_default() <= edition);
        let Some(default) = applicable.max_by_key(|d| d.edition) else {
            return Err(format!(
                "No valid default found for edition {edition} in feature field {name}"
            ));
        };
        let text = default.value.as_deref().unwrap_or_default();
        let value = match (pool[*id].enum_type, text) {
            (Some(enum_type), _) => pool
                .find_enum_value_by_name(enum_type, text)
                .map(|value| Value::Enum(pool[value].number)),
            (None, "true") => Some(Value::Bool(true)),
            (None, "false") => Some(Value::Bool(false)),
            (None, _) => None,
        };
        let Some(value) = value else {
            return Err(format!(
                "Parsing error in edition_defaults for feature field {name}. Could not parse: \
                 {text}"
            ));
        };
        let target = if is_fixed {
            &mut *fixed
        } else {
            &mut *overridable
        };
        target.put(pool, *id, value);
    }
    Ok(())
}

/// Checks that an element only uses options and features that exist in the
/// edition of its file.
pub(crate) fn check_lifetimes(
    pool: &DescriptorPool,
    edition: Edition,
    element: Element,
) -> Vec<(Severity, String)> {
    let settings = pool.settings_bytes(element).into_iter();
    settings
        .flat_map(|(type_name, bytes)| options_lifetimes(pool, edition, type_name, &bytes))
        .collect()
}

/// As `check_lifetimes`, for one message with options or features. Errors
/// come before warnings.
pub fn options_lifetimes(
    pool: &DescriptorPool,
    edition: Edition,
    type_name: &str,
    bytes: &[u8],
) -> Vec<(Severity, String)> {
    let (pool, message_type) = match pool.find_message(type_name) {
        Some(id) => (pool, Some(id)),
        None => (builtin::pool(), builtin::pool().find_message(type_name)),
    };
    let message = message_type.and_then(|id| DynamicMessage::from_bytes(pool, id, bytes).ok());
    let mut problems = Vec::new();
    if let Some(message) = message {
        check_message_lifetimes(pool, edition, &message, &mut problems);
        problems.sort_by_key(|(severity, _)| *severity == Severity::Warning);
    }
    problems
}

fn check_message_lifetimes(
    pool: &DescriptorPool,
    edition: Edition,
    message: &DynamicMessage,
    problems: &mut Vec<(Severity, String)>,
) {
    for field in message.present_fields(pool) {
        let node = &pool[field.field];
        for value in &field.values {
            match (value, node.enum_type) {
                (Value::Message(nested), _) => {
                    check_message_lifetimes(pool, edition, nested, problems);
                }
                (Value::Enum(number), Some(enum_type)) => {
                    let value = pool.find_enum_value_by_number(enum_type, *number);
                    let options = value.and_then(|id| pool[id].settings.options.as_ref());
                    if let (Some(id), Some(options)) = (value, options) {
                        let support = options.feature_support.as_ref();
                        check_lifetime(edition, &pool[id].full_name, support, problems);
                    }
                }
                _ => {}
            }
        }
        let options = node.settings.options.as_ref();
        let support = options.and_then(|o| o.feature_support.as_ref());
        check_lifetime(edition, &node.full_name, support, problems);
    }
}

fn check_lifetime(
    edition: Edition,
    name: &str,
    support: Option<&FeatureSupport>,
    problems: &mut Vec<(Severity, String)>,
) {
    let Some(support) = support else {
        return;
    };
    let introduced = support.edition_introduced.unwrap_or_default();
    if edition < introduced {
        let message = format!(
            "{name} wasn't introduced until edition {introduced} and can't be used in edition \
             {edition}"
        );
        problems.push((Severity::Error, message));
    }
    match (support.edition_removed, support.edition_deprecated) {
        (Some(removed), _) if edition >= removed => {
            let reason = match &support.removal_error {
                Some(reason) => format!(": {reason}"),
                None => String::new(),
            };
            let message = format!("{name} has been removed in edition {removed}{reason}");
            problems.push((Severity::Error, message));
        }
        (_, Some(deprecated)) if edition >= deprecated => {
            let warning = support.deprecation_warning.as_deref().unwrap_or_default();
            let message = format!("{name} has been deprecated in edition {deprecated}: {warning}");
            problems.push((Severity::Warning, message));
        }
        _ => {}
    }
}

/// Checks that the editions in a `feature_support` option are consistent.
pub fn validate_support(support: &FeatureSupport, name: &str) -> Result<(), String> {
    let introduced = support.edition_introduced.unwrap_or_default();
    let has_warning = support.deprecation_warning.is_some();
    let problem = match support.edition_deprecated {
        Some(deprecated) if deprecated < introduced => {
            Some("was deprecated before it was introduced.")
        }
        Some(_) if !has_warning => {
            Some("is deprecated but does not specify a deprecation warning.")
        }
        None if has_warning => {
            Some("specifies a deprecation warning but is not marked deprecated in any edition.")
        }
        _ => None,
    };
    let problem = problem.or(match support.edition_removed {
        Some(removed) if support.edition_deprecated.unwrap_or_default() >= removed => {
            Some("was deprecated after it was removed.")
        }
        Some(removed) if removed < introduced => Some("was removed before it was introduced."),
        Some(removed) if removed != introduced && support.removal_error.is_none() => {
            Some("has been removed but does not specify a removal error.")
        }
        None if support.removal_error.is_some() => {
            Some("specifies a removal error but is not marked removed in any edition.")
        }
        _ => None,
    });
    match problem {
        Some(problem) => Err(format!("{name} {problem}")),
        None => Ok(()),
    }
}

/// Checks the `feature_support` of a field and of the values of its enum.
pub fn validate_field_support(pool: &DescriptorPool, id: FieldId) -> Result<(), String> {
    let field = &pool[id];
    let options = field.settings.options.as_ref();
    let Some(parent) = options.and_then(|o| o.feature_support.as_ref()) else {
        return Ok(());
    };
    let field_name = &field.full_name;
    validate_support(parent, field_name)?;
    let values = field.enum_type.map(|id| pool[id].values.as_slice());
    for value in values.unwrap_or_default() {
        let value = &pool[*value];
        let options = value.settings.options.as_ref();
        let Some(own) = options.and_then(|o| o.feature_support.as_ref()) else {
            continue;
        };
        let mut support = parent.clone();
        support.merge_bytes(&own.to_bytes()).unwrap_or_default();
        let name = &value.full_name;
        validate_support(&support, name)?;
        if support.edition_introduced < parent.edition_introduced {
            return Err(format!(
                "value {name} was introduced before {field_name} was."
            ));
        }
        if parent.edition_removed.is_some() && support.edition_removed > parent.edition_removed {
            return Err(format!("value {name} was removed after {field_name} was."));
        }
        if parent.edition_deprecated.is_some()
            && support.edition_deprecated > parent.edition_deprecated
        {
            return Err(format!(
                "value {name} was deprecated after {field_name} was."
            ));
        }
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn core_defaults_agree_with_the_embedded_descriptor_proto() {
        // Arrange
        let written = core_defaults();

        // Act
        let compiled = compile_defaults(builtin::pool(), &[], MINIMUM_EDITION, MAXIMUM_EDITION);

        // Assert
        let compiled = compiled.unwrap();
        for edition in [
            Edition::PROTO2,
            Edition::PROTO3,
            Edition::V2023,
            Edition::V2026,
        ] {
            let expected = FeatureResolver::new(edition, &compiled, false).unwrap();
            let actual = FeatureResolver::new(edition, &written, false).unwrap();
            assert_eq!(actual.defaults, expected.defaults, "edition {edition}");
        }
    }
}
