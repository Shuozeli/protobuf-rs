//! Checks of features and options that only matter for C++.

use crate::analyzer::pool::{Element, EnumId, FieldId, FileId, ValueKind};
use crate::schema::{FieldCType, FieldType, UnknownFieldSet, UnknownValue};

use crate::languages::cpp::context::{feature, Context};

/// Number of the extension `pb.cpp` of `FeatureSet`.
const CPP_FEATURES: u32 = 1000;
const CORD: u64 = 2;

impl Context<'_> {
    /// The value of a C++ feature that is set on the field itself.
    fn own_feature(&self, field: FieldId, feature: u32) -> Option<u64> {
        let features = self.pool[field].settings.own_features.as_ref()?;
        let mut value = None;
        for extension in &features.unknown_fields.fields {
            let UnknownValue::LengthDelimited(bytes) = &extension.value else {
                continue;
            };
            if extension.number != CPP_FEATURES {
                continue;
            }
            let features = UnknownFieldSet::from_bytes(bytes).ok()?;
            for field in features.fields {
                if let UnknownValue::Varint(number) = field.value {
                    if field.number == feature {
                        value = Some(number);
                    }
                }
            }
        }
        value
    }

    fn is_enum_map(&self, field: FieldId) -> bool {
        let entry = self.pool[field].message_type;
        let entry = entry.filter(|_| self.pool.is_map(field));
        let is_enum = |id: &FieldId| self.pool[*id].kind() == FieldType::Enum;
        entry.is_some_and(|entry| self.pool[entry].fields.iter().any(is_enum))
    }

    fn check_field(&self, id: FieldId) -> Vec<String> {
        let node = &self.pool[id];
        let name = &node.full_name;
        let ctype = node.legacy_ctype;
        let string_type = self.own_feature(id, feature::STRING_TYPE);
        let is_closed = self.field_feature(id, feature::LEGACY_CLOSED_ENUM) != 0;
        let is_enum = |_: EnumId| is_closed && !node.has_presence() && !node.is_repeated();
        let in_map_entry = node
            .containing_type
            .is_some_and(|parent| self.pool.is_map_entry(parent));
        let mut errors = Vec::new();
        if node.enum_type.is_some_and(is_enum) {
            errors.push(format!(
                "Field {name} has a closed enum type with implicit presence."
            ));
        }
        if !in_map_entry
            && self.own_feature(id, feature::LEGACY_CLOSED_ENUM).is_some()
            && node.value_kind() != ValueKind::Enum
            && !self.is_enum_map(id)
        {
            errors.push(format!(
                "Field {name} specifies the legacy_closed_enum feature but has non-enum type."
            ));
        }
        let is_cord = string_type == Some(CORD) || ctype == Some(FieldCType::Cord);
        if is_cord && node.is_extension {
            errors.push(format!(
                "Extension {name} specifies CORD string type which is not supported for \
                 extensions."
            ));
        }
        let is_string = node.value_kind() == ValueKind::String;
        if (string_type.is_some() || ctype.is_some()) && !is_string {
            errors.push(format!(
                "Field {name} specifies string_type, but is not a string nor bytes field."
            ));
        }
        if string_type.is_some() && ctype.is_some() {
            errors.push(format!(
                "Field {name} specifies both string_type and ctype which is not supported."
            ));
        }
        errors
    }

    /// Checks all fields of a file. The last mistake is the one to report.
    pub fn validate_fields(&self, file: FileId) -> Result<(), String> {
        let elements = self.pool.elements(file).into_iter();
        let fields = elements.filter_map(|element| match element {
            Element::Field(id) => Some(id),
            _ => None,
        });
        let fields: Vec<FieldId> = fields.collect();
        let errors = fields.iter().flat_map(|id| self.check_field(*id));
        if let Some(error) = errors.last() {
            return Err(error);
        }
        if let Some(id) = fields.iter().find(|id| self.is_weak(**id)) {
            let name = &self.pool[*id].full_name;
            return Err(format!("Weak fields such as {name} are not supported."));
        }
        Ok(())
    }
}
