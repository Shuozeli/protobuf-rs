//! What the generators for the elements of a file have in common.

use crate::analyzer::pool::{DescriptorPool, FieldId, FileId, MessageId, OneofId};
use crate::schema::OptimizeMode;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::languages::java::class_names::ClassNames;
use crate::languages::java::features;
use crate::languages::java::names::{
    camel_case_field_name, capitalized_field_name, underscores_to_camel_case,
};
use crate::languages::java::options::Options;

/// Names of a field in the generated code.
#[derive(Debug, Default)]
pub struct FieldNames {
    pub name: String,
    pub capitalized_name: String,
    /// Why the names contain the number of the field, if they do.
    pub conflict: Option<String>,
}

/// Names of a oneof in the generated code.
#[derive(Debug)]
pub struct OneofNames {
    pub name: String,
    pub capitalized_name: String,
}

pub struct Context<'a> {
    pub pool: &'a DescriptorPool,
    pub file: FileId,
    pub options: Options,
    pub classes: ClassNames<'a>,
    fields: HashMap<FieldId, FieldNames>,
    oneofs: HashMap<OneofId, OneofNames>,
    with_required_fields: RefCell<HashMap<MessageId, bool>>,
}

impl<'a> Context<'a> {
    /// Finds names for all fields.
    pub fn new(pool: &'a DescriptorPool, file: FileId, options: Options) -> Self {
        let mut context = Self {
            pool,
            file,
            options,
            classes: ClassNames::new(pool),
            fields: HashMap::new(),
            oneofs: HashMap::new(),
            with_required_fields: RefCell::default(),
        };
        for message in &pool[file].messages {
            context.name_members(*message);
        }
        context
    }

    fn name_members(&mut self, message: MessageId) {
        let message = &self.pool[message];
        for nested in &message.nested {
            self.name_members(*nested);
        }
        self.name_fields(&message.fields);
        for id in &message.oneofs {
            let name = &self.pool[*id].name;
            let names = OneofNames {
                name: underscores_to_camel_case(name, false),
                capitalized_name: underscores_to_camel_case(name, true),
            };
            self.oneofs.insert(*id, names);
        }
    }

    fn name_fields(&mut self, ids: &[FieldId]) {
        let names = ids.iter().map(|id| FieldNames {
            name: camel_case_field_name(self.pool, *id),
            capitalized_name: capitalized_field_name(self.pool, *id),
            conflict: None,
        });
        let mut names: Vec<FieldNames> = names.collect();
        for (i, id) in ids.iter().enumerate() {
            for (j, other) in ids.iter().enumerate().skip(i + 1) {
                let pair = [(*id, &names[i]), (*other, &names[j])];
                if let Some(conflict) = self.find_conflict(pair) {
                    names[i].conflict = Some(conflict.clone());
                    names[j].conflict = Some(conflict);
                }
            }
        }
        for (id, mut names) in ids.iter().zip(names) {
            if names.conflict.is_some() {
                let number = self.pool[*id].number.to_string();
                names.name.push_str(&number);
                names.capitalized_name.push_str(&number);
            }
            self.fields.insert(*id, names);
        }
    }

    fn find_conflict(&self, pair: [(FieldId, &FieldNames); 2]) -> Option<String> {
        let [first, second] = pair;
        if first.1.capitalized_name == second.1.capitalized_name {
            return Some(format!(
                "capitalized name of field \"{}\" conflicts with field \"{}\"",
                self.pool[first.0].name, self.pool[second.0].name
            ));
        }
        self.find_accessor_conflict(first, second)
            .or_else(|| self.find_accessor_conflict(second, first))
    }

    /// Looks for a method for `field` that is also a getter of `other`.
    fn find_accessor_conflict(
        &self,
        (id, names): (FieldId, &FieldNames),
        (other_id, other_names): (FieldId, &FieldNames),
    ) -> Option<String> {
        let name = &names.capitalized_name;
        let suffix = other_names.capitalized_name.strip_prefix(name.as_str())?;
        let field = &self.pool[id];
        let other = &self.pool[other_id];
        let kinds = match suffix {
            "Count" | "List" if field.is_repeated() && !other.is_repeated() => {
                ("repeated", "singular")
            }
            "Value" if features::supports_unknown_enum_values(self.pool, id) => ("enum", "regular"),
            _ => return None,
        };
        Some(format!(
            "both {} field \"{}\" and {} field \"{}\" generate the method \"get{name}{suffix}()\"",
            kinds.0, field.name, kinds.1, other.name
        ))
    }

    /// Names of a field that is not an extension.
    pub fn field_names(&self, id: FieldId) -> &FieldNames {
        &self.fields[&id]
    }

    pub fn oneof_names(&self, id: OneofId) -> &OneofNames {
        &self.oneofs[&id]
    }

    /// The oneof of a field unless it only stands for `optional`.
    pub fn real_oneof(&self, id: FieldId) -> Option<OneofId> {
        let oneof = self.pool[id].containing_oneof;
        oneof.filter(|oneof| !self.pool.is_synthetic(*oneof))
    }

    /// The oneofs of a message that do not only stand for `optional`.
    pub fn real_oneofs(&self, id: MessageId) -> Vec<OneofId> {
        let oneofs = self.pool[id].oneofs.iter().copied();
        oneofs
            .filter(|oneof| !self.pool.is_synthetic(*oneof))
            .collect()
    }

    /// Whether messages have methods made for them instead of relying on
    /// reflection.
    pub fn has_generated_methods(&self) -> bool {
        let options = self.pool[self.file].settings.options.as_ref();
        let optimize_for = options.and_then(|options| options.optimize_for);
        self.options.enforce_lite || optimize_for != Some(OptimizeMode::CodeSize)
    }

    /// Whether a message or one in it may have required fields. Extensions
    /// may have some.
    pub fn has_required_fields(&self, id: MessageId) -> bool {
        if let Some(known) = self.with_required_fields.borrow().get(&id) {
            return *known;
        }
        let found = self.find_required_field(id, &mut HashSet::new());
        self.with_required_fields.borrow_mut().insert(id, found);
        found
    }

    fn find_required_field(&self, id: MessageId, seen: &mut HashSet<MessageId>) -> bool {
        let message = &self.pool[id];
        if !seen.insert(id) {
            return false;
        }
        !message.extension_ranges.is_empty()
            || message.fields.iter().any(|id| {
                let field = &self.pool[*id];
                let message_type = field.message_type;
                field.is_required()
                    || message_type.is_some_and(|id| self.find_required_field(id, seen))
            })
    }

    /// Prefix for the declaration of something deprecated.
    pub fn deprecation(is_deprecated: Option<bool>) -> &'static str {
        if is_deprecated == Some(true) {
            "@java.lang.Deprecated "
        } else {
            ""
        }
    }
}
