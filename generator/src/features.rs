//! Features that only concern one language, such as `pb.cpp`.

use protoc_rs_analyzer::features::{compile_defaults, MAXIMUM_EDITION, MINIMUM_EDITION};
use protoc_rs_analyzer::pool::{DescriptorPool, Element, FileId};
use protoc_rs_schema::{Edition, UnknownFieldSet, UnknownValue};

/// An extension of `google.protobuf.FeatureSet`. All its fields are enums or
/// bools.
#[derive(Debug)]
pub struct LanguageFeatures {
    /// Number of the extension.
    number: u32,
    /// Values by the first edition they are the defaults of.
    defaults: Vec<(Edition, UnknownFieldSet)>,
}

/// The value of a field in the serialized messages with a number.
fn find_value(fields: &UnknownFieldSet, message: u32, field: u32) -> Option<i32> {
    let messages = fields.fields.iter().rev().filter(|f| f.number == message);
    let mut values = messages.filter_map(|message| {
        let UnknownValue::LengthDelimited(bytes) = &message.value else {
            return None;
        };
        let fields = UnknownFieldSet::from_bytes(bytes).ok()?;
        let mut values = fields.fields.iter().rev().filter(|f| f.number == field);
        values.find_map(|field| match field.value {
            UnknownValue::Varint(value) => Some(value as i32),
            _ => None,
        })
    });
    values.next()
}

impl LanguageFeatures {
    /// Looks up an extension that comes with this program.
    ///
    /// # Panics
    ///
    /// If there is no such extension.
    pub fn new(extension: &str) -> Self {
        let pool = protoc_rs_analyzer::builtin_pool();
        let id = pool.find_extension(extension);
        let id = id.unwrap_or_else(|| panic!("unknown extension {extension}"));
        let defaults = compile_defaults(pool, &[id], MINIMUM_EDITION, MAXIMUM_EDITION);
        let defaults = defaults.unwrap_or_else(|error| panic!("{extension}: {error}"));
        let defaults = defaults.defaults.into_iter().map(|default| {
            let parts = [default.fixed_features, default.overridable_features];
            let fields = parts
                .into_iter()
                .flatten()
                .flat_map(|part| part.unknown_fields.fields);
            let mut all = UnknownFieldSet::default();
            for field in fields {
                all.push(field.number, field.value);
            }
            (default.edition.unwrap_or_default(), all)
        });
        Self {
            number: pool[id].number as u32,
            defaults: defaults.collect(),
        }
    }

    /// The value of a feature for an element of a file.
    pub fn get(&self, pool: &DescriptorPool, file: FileId, element: Element, field: u32) -> i32 {
        let own = &pool.features_of(element).unknown_fields;
        if let Some(value) = find_value(own, self.number, field) {
            return value;
        }
        let edition = pool[file].edition;
        let defaults = self
            .defaults
            .iter()
            .rev()
            .find(|(first, _)| *first <= edition);
        defaults
            .and_then(|(_, fields)| find_value(fields, self.number, field))
            .unwrap_or(0)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use protoc_rs_analyzer::{compile, BuildConfig, CombinedResolver, FileResolver};

    struct Source(&'static str);

    impl FileResolver for Source {
        fn resolve(&self, name: &str) -> Option<String> {
            (name == "a.proto").then(|| self.0.to_string())
        }
    }

    const STRING_TYPE: u32 = 2;

    fn string_types(source: &'static str) -> Vec<i32> {
        let source = Source(source);
        let resolver = CombinedResolver::new(&source);
        let compiled = compile(&["a.proto"], &resolver, BuildConfig::default());
        assert!(
            compiled.diagnostics.is_empty(),
            "{:?}",
            compiled.diagnostics
        );
        let (pool, file) = (&compiled.pool, compiled.files[0]);
        let features = LanguageFeatures::new("pb.cpp");
        let fields = &pool[pool[file].messages[0]].fields;
        let values = fields
            .iter()
            .map(|field| features.get(pool, file, Element::Field(*field), STRING_TYPE));
        values.collect()
    }

    #[test]
    fn defaults_depend_on_the_edition() {
        // Arrange
        let sources = [
            "edition = \"2023\"; message A { string a = 1; }",
            "edition = \"2024\"; message A { string a = 1; }",
        ];

        // Act
        let values = sources.map(string_types);

        // Assert
        let (string, view) = (3, 1);
        assert_eq!(values, [vec![string], vec![view]]);
    }

    #[test]
    fn values_are_inherited_until_overridden() {
        // Arrange
        let source = r#"
            edition = "2023";
            import "google/protobuf/cpp_features.proto";
            option features.(pb.cpp).string_type = VIEW;
            message A {
                string a = 1;
                string b = 2 [features.(pb.cpp).string_type = CORD];
            }
        "#;

        // Act
        let values = string_types(source);

        // Assert
        let (view, cord) = (1, 2);
        assert_eq!(values, [view, cord]);
    }
}
