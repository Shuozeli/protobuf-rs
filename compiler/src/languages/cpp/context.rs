//! What all parts of the generator need to know.

use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::analyzer::names::to_camel_case;
use crate::analyzer::pool::{DescriptorPool, Element, EnumId, FieldId, FileId, MessageId};
use crate::generator::{Annotation, LanguageFeatures};
use crate::schema::{AnnotationSemantic, OptimizeMode};

use crate::languages::cpp::options::Options;
use crate::languages::cpp::scc::Components;

/// Field numbers in `pb.CppFeatures`.
pub mod feature {
    pub const LEGACY_CLOSED_ENUM: u32 = 1;
    pub const STRING_TYPE: u32 = 2;
    pub const ENUM_NAME_USES_STRING_VIEW: u32 = 3;
    pub const REPEATED_TYPE: u32 = 4;
}

pub struct Context<'a> {
    pub pool: &'a DescriptorPool,
    pub options: Options,
    /// Whether the current file gets field listener events.
    pub inject_field_listener_events: bool,
    features: LanguageFeatures,
    pub(crate) components: RefCell<Components>,
    pub(crate) optimize_modes: RefCell<HashMap<FileId, OptimizeMode>>,
    /// Fields of a message whose camel case name belongs to another field.
    ambiguous_fields: RefCell<HashMap<MessageId, HashSet<FieldId>>>,
}

impl<'a> Context<'a> {
    pub fn new(pool: &'a DescriptorPool, options: Options) -> Self {
        Self {
            pool,
            inject_field_listener_events: options.inject_field_listener_events,
            options,
            features: LanguageFeatures::new("pb.cpp"),
            components: RefCell::default(),
            optimize_modes: RefCell::default(),
            ambiguous_fields: RefCell::default(),
        }
    }

    pub fn select_file(&mut self, file: FileId) {
        let files = &self.options.field_listener_files;
        self.inject_field_listener_events =
            self.options.inject_field_listener_events || files.contains(&self.pool[file].name);
    }

    /// What to record for a name in the generated code, if anything.
    pub fn annotation(
        &self,
        element: Element,
        semantic: Option<AnnotationSemantic>,
    ) -> Option<Annotation> {
        self.options.annotate_headers.then(|| Annotation {
            source_file: self.pool[self.pool.file_of_element(element)].name.clone(),
            path: self.pool.path_of(element),
            semantic,
        })
    }

    pub fn field_feature(&self, field: FieldId, feature: u32) -> i32 {
        let file = self.pool[field].file;
        let element = Element::Field(field);
        self.features.get(self.pool, file, element, feature)
    }

    pub fn enum_feature(&self, id: EnumId, feature: u32) -> i32 {
        let file = self.pool[id].file;
        self.features
            .get(self.pool, file, Element::Enum(id), feature)
    }

    /// Whether an earlier field of the message has the same camel case name.
    pub fn has_ambiguous_name(&self, message: MessageId, field: FieldId) -> bool {
        let mut cache = self.ambiguous_fields.borrow_mut();
        let ambiguous = cache
            .entry(message)
            .or_insert_with(|| self.find_ambiguous_fields(message));
        ambiguous.contains(&field)
    }

    fn find_ambiguous_fields(&self, message: MessageId) -> HashSet<FieldId> {
        let mut fields = self.pool[message].fields.clone();
        fields.sort_by_key(|id| self.pool[*id].number);
        let mut names = HashSet::new();
        fields.retain(|id| !names.insert(to_camel_case(&self.pool[*id].name, true)));
        fields.into_iter().collect()
    }
}
