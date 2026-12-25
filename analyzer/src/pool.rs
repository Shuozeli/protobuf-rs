//! Linked descriptors of a set of `.proto` files.
//!
//! All descriptors live in arenas owned by [`DescriptorPool`] and refer to
//! each other by index. Files are added by the builder, which removes
//! everything a file added when the file turns out to have errors.

use protoc_rs_schema::wire::DescriptorMessage;
use protoc_rs_schema::*;
use std::collections::{BTreeMap, HashMap};
use std::ops::Index;
use std::sync::Arc;

use crate::builder::ElementOptions;
use crate::copy_to::options_of;

use crate::builtin;

pub const MAX_FIELD_NUMBER: i32 = (1 << 29) - 1;
pub const FIRST_RESERVED_NUMBER: i32 = 19000;
pub const LAST_RESERVED_NUMBER: i32 = 19999;

pub fn reserved_number_message() -> String {
    format!(
        "Field numbers {FIRST_RESERVED_NUMBER} through {LAST_RESERVED_NUMBER} are reserved for \
         the protocol buffer library implementation."
    )
}

macro_rules! arena {
    ($($(#[$meta:meta])* $id:ident => $node:ident in $arena:ident;)*) => {
        $(
            $(#[$meta])*
            #[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
            pub struct $id(u32);

            impl Index<$id> for DescriptorPool {
                type Output = $node;

                fn index(&self, id: $id) -> &$node {
                    &self.$arena[id.0 as usize]
                }
            }

            impl std::ops::IndexMut<$id> for DescriptorPool {
                fn index_mut(&mut self, id: $id) -> &mut $node {
                    &mut self.$arena[id.0 as usize]
                }
            }

            impl $node {
                pub(crate) fn add_to(self, pool: &mut DescriptorPool) -> $id {
                    pool.$arena.push(self);
                    $id(pool.$arena.len() as u32 - 1)
                }
            }
        )*

        #[derive(Clone, Copy)]
        struct ArenaSizes { $($arena: usize,)* }

        impl DescriptorPool {
            fn arena_sizes(&self) -> ArenaSizes {
                ArenaSizes { $($arena: self.$arena.len(),)* }
            }

            fn truncate_arenas(&mut self, sizes: ArenaSizes) {
                $( self.$arena.truncate(sizes.$arena); )*
            }
        }
    };
}

arena! {
    FileId => File in files;
    MessageId => Message in messages;
    FieldId => Field in fields;
    OneofId => Oneof in oneofs;
    EnumId => Enum in enums;
    EnumValueId => EnumValue in enum_values;
    ServiceId => Service in services;
    MethodId => Method in methods;
}

/// Options and features every kind of element has.
#[derive(Debug, Clone)]
pub struct Settings<O> {
    /// `None` when the source has no options at all. The features are kept in
    /// `own_features` instead.
    pub options: Option<O>,
    /// Features set on the element itself.
    pub own_features: Option<FeatureSet>,
    /// Features after inheritance.
    pub features: Arc<FeatureSet>,
}

impl<O> Settings<O> {
    pub(crate) fn new(options: Option<O>) -> Self {
        Self {
            options,
            own_features: None,
            features: Arc::default(),
        }
    }
}

fn named_options<O: ElementOptions>(settings: &Settings<O>) -> Option<(&'static str, Vec<u8>)> {
    options_of(settings).map(|options| (O::FULL_NAME, options.to_bytes()))
}

impl<O: DescriptorMessage> Settings<O> {
    fn to_named_bytes(&self) -> Vec<(&'static str, Vec<u8>)> {
        let features = self.own_features.as_ref();
        let features = features.map(|f| (FeatureSet::FULL_NAME, f.to_bytes()));
        let options = self.options.as_ref().map(|o| (O::FULL_NAME, o.to_bytes()));
        features.into_iter().chain(options).collect()
    }
}

#[derive(Debug, Clone)]
pub struct File {
    pub name: String,
    pub package: String,
    pub edition: Edition,
    pub dependencies: Vec<FileId>,
    /// Indexes into `dependencies`.
    pub public_dependencies: Vec<i32>,
    /// Indexes into `dependencies`.
    pub weak_dependencies: Vec<i32>,
    pub option_dependencies: Vec<String>,
    pub messages: Vec<MessageId>,
    pub enums: Vec<EnumId>,
    pub services: Vec<ServiceId>,
    pub extensions: Vec<FieldId>,
    pub settings: Settings<FileOptions>,
    pub source_code_info: Option<SourceCodeInfo>,
    /// Fields and extensions declared in this file, by the message they
    /// belong to and their number.
    pub(crate) fields_by_number: HashMap<(MessageId, i32), FieldId>,
}

#[derive(Debug, Clone)]
pub struct Message {
    pub name: String,
    pub full_name: String,
    pub file: FileId,
    pub containing_type: Option<MessageId>,
    /// Path in `FileDescriptorProto`, as in `SourceCodeInfo`.
    pub path: Vec<i32>,
    pub fields: Vec<FieldId>,
    pub oneofs: Vec<OneofId>,
    pub nested: Vec<MessageId>,
    pub enums: Vec<EnumId>,
    pub extensions: Vec<FieldId>,
    pub extension_ranges: Vec<ExtensionRangeNode>,
    /// Start is inclusive, end is exclusive.
    pub reserved_ranges: Vec<(i32, i32)>,
    pub reserved_names: Vec<String>,
    pub visibility: Visibility,
    pub settings: Settings<MessageOptions>,
    /// Fields `1..=n` come first in the message, in order.
    pub(crate) sequential_field_limit: i32,
}

/// Start is inclusive, end is exclusive.
#[derive(Debug, Clone)]
pub struct ExtensionRangeNode {
    pub start: i32,
    pub end: i32,
    pub settings: Settings<ExtensionRangeOptions>,
}

/// The in-memory type of a field's value.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueKind {
    Int32,
    Int64,
    Uint32,
    Uint64,
    Double,
    Float,
    Bool,
    Enum,
    /// `string` and `bytes`.
    String,
    /// Messages and groups.
    Message,
}

pub fn value_kind(field_type: FieldType) -> ValueKind {
    match field_type {
        FieldType::Double => ValueKind::Double,
        FieldType::Float => ValueKind::Float,
        FieldType::Int64 | FieldType::Sint64 | FieldType::Sfixed64 => ValueKind::Int64,
        FieldType::Uint64 | FieldType::Fixed64 => ValueKind::Uint64,
        FieldType::Int32 | FieldType::Sint32 | FieldType::Sfixed32 => ValueKind::Int32,
        FieldType::Uint32 | FieldType::Fixed32 => ValueKind::Uint32,
        FieldType::Bool => ValueKind::Bool,
        FieldType::String | FieldType::Bytes => ValueKind::String,
        FieldType::Group | FieldType::Message => ValueKind::Message,
        FieldType::Enum => ValueKind::Enum,
    }
}

/// Default of a singular field.
#[derive(Debug, Clone, PartialEq)]
pub enum DefaultValue {
    Int32(i32),
    Int64(i64),
    Uint32(u32),
    Uint64(u64),
    Double(f64),
    Float(f32),
    Bool(bool),
    Enum(EnumValueId),
    String(Vec<u8>),
    /// Messages, and enums until they are linked.
    Unset,
}

#[derive(Debug, Clone)]
pub struct Field {
    pub name: String,
    pub full_name: String,
    pub json_name: String,
    /// Whether the source sets the JSON name.
    pub has_json_name: bool,
    pub file: FileId,
    /// Position among the fields or extensions of its scope.
    pub index: usize,
    pub path: Vec<i32>,
    pub number: i32,
    pub label: FieldLabel,
    /// Known once the file is linked.
    pub field_type: Option<FieldType>,
    pub is_extension: bool,
    pub proto3_optional: bool,
    /// For extensions this is the extended message.
    pub containing_type: Option<MessageId>,
    /// The message an extension is declared in.
    pub extension_scope: Option<MessageId>,
    pub containing_oneof: Option<OneofId>,
    pub message_type: Option<MessageId>,
    pub enum_type: Option<EnumId>,
    pub has_default_value: bool,
    pub default_value: DefaultValue,
    pub settings: Settings<FieldOptions>,
    pub legacy_ctype: Option<FieldCType>,
    pub(crate) declared_label: Option<FieldLabel>,
    pub(crate) declared_type: Option<FieldType>,
}

impl Field {
    pub fn is_repeated(&self) -> bool {
        self.label == FieldLabel::Repeated
    }

    /// Type of a linked field.
    pub fn kind(&self) -> FieldType {
        self.field_type.unwrap_or(FieldType::Message)
    }

    pub fn value_kind(&self) -> ValueKind {
        value_kind(self.kind())
    }

    pub fn is_required(&self) -> bool {
        self.settings.features.field_presence == Some(FieldPresence::LegacyRequired)
    }

    pub fn is_packable(&self) -> bool {
        self.is_repeated() && self.kind().is_packable()
    }

    pub fn is_packed(&self) -> bool {
        self.is_packable()
            && self.settings.features.repeated_field_encoding == Some(RepeatedFieldEncoding::Packed)
    }

    pub fn has_presence(&self) -> bool {
        !self.is_repeated()
            && (self.value_kind() == ValueKind::Message
                || self.is_extension
                || self.containing_oneof.is_some()
                || self.settings.features.field_presence != Some(FieldPresence::Implicit))
    }

    pub fn requires_utf8_validation(&self) -> bool {
        self.kind() == FieldType::String
            && self.settings.features.utf8_validation == Some(Utf8Validation::Verify)
    }
}

#[derive(Debug, Clone)]
pub struct Oneof {
    pub name: String,
    pub full_name: String,
    pub containing_type: MessageId,
    pub index: usize,
    pub path: Vec<i32>,
    pub fields: Vec<FieldId>,
    pub settings: Settings<OneofOptions>,
}

#[derive(Debug, Clone)]
pub struct Enum {
    pub name: String,
    pub full_name: String,
    pub file: FileId,
    pub containing_type: Option<MessageId>,
    pub path: Vec<i32>,
    pub values: Vec<EnumValueId>,
    /// Start and end are inclusive.
    pub reserved_ranges: Vec<(i32, i32)>,
    pub reserved_names: Vec<String>,
    pub visibility: Visibility,
    pub settings: Settings<EnumOptions>,
}

impl Enum {
    pub fn is_closed(&self) -> bool {
        self.settings.features.enum_type == Some(EnumType::Closed)
    }
}

#[derive(Debug, Clone)]
pub struct EnumValue {
    pub name: String,
    /// Values are siblings of their enum, so this has the enum's scope.
    pub full_name: String,
    pub number: i32,
    pub parent: EnumId,
    pub path: Vec<i32>,
    pub settings: Settings<EnumValueOptions>,
}

#[derive(Debug, Clone)]
pub struct Service {
    pub name: String,
    pub full_name: String,
    pub file: FileId,
    pub path: Vec<i32>,
    pub methods: Vec<MethodId>,
    pub settings: Settings<ServiceOptions>,
}

#[derive(Debug, Clone)]
pub struct Method {
    pub name: String,
    pub full_name: String,
    pub service: ServiceId,
    pub path: Vec<i32>,
    /// Known once the file is linked.
    pub input_type: Option<MessageId>,
    /// Known once the file is linked.
    pub output_type: Option<MessageId>,
    pub client_streaming: bool,
    pub server_streaming: bool,
    pub settings: Settings<MethodOptions>,
}

/// What a fully-qualified name stands for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Symbol {
    Message(MessageId),
    Field(FieldId),
    Oneof(OneofId),
    Enum(EnumId),
    EnumValue(EnumValueId),
    Service(ServiceId),
    Method(MethodId),
    /// With the first file that declares the package.
    Package(FileId),
}

impl Symbol {
    pub fn is_type(self) -> bool {
        matches!(self, Self::Message(_) | Self::Enum(_))
    }

    /// Whether other names can be nested in it.
    pub fn is_aggregate(self) -> bool {
        matches!(
            self,
            Self::Message(_) | Self::Enum(_) | Self::Package(_) | Self::Service(_)
        )
    }

    pub fn is_package(self) -> bool {
        matches!(self, Self::Package(_))
    }
}

/// An element of a file, in the order used by checks and listings.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Element {
    File(FileId),
    Message(MessageId),
    Enum(EnumId),
    EnumValue(EnumValueId),
    Oneof(OneofId),
    Field(FieldId),
    /// Message and position of the range.
    ExtensionRange(MessageId, usize),
    Service(ServiceId),
    Method(MethodId),
}

/// Runs an expression with the settings of an element, whatever its type.
macro_rules! with_settings {
    ($pool:expr, $element:expr, $settings:ident => $body:expr) => {
        match $element {
            Element::File(id) => {
                let $settings = &$pool[id].settings;
                $body
            }
            Element::Message(id) => {
                let $settings = &$pool[id].settings;
                $body
            }
            Element::Enum(id) => {
                let $settings = &$pool[id].settings;
                $body
            }
            Element::EnumValue(id) => {
                let $settings = &$pool[id].settings;
                $body
            }
            Element::Oneof(id) => {
                let $settings = &$pool[id].settings;
                $body
            }
            Element::Field(id) => {
                let $settings = &$pool[id].settings;
                $body
            }
            Element::ExtensionRange(id, i) => {
                let $settings = &$pool[id].extension_ranges[i].settings;
                $body
            }
            Element::Service(id) => {
                let $settings = &$pool[id].settings;
                $body
            }
            Element::Method(id) => {
                let $settings = &$pool[id].settings;
                $body
            }
        }
    };
}

struct Checkpoint {
    arenas: ArenaSizes,
    symbols: usize,
    files: usize,
    extensions: usize,
}

/// Descriptors of a set of files that import each other.
#[derive(Default)]
pub struct DescriptorPool {
    files: Vec<File>,
    messages: Vec<Message>,
    fields: Vec<Field>,
    oneofs: Vec<Oneof>,
    enums: Vec<Enum>,
    enum_values: Vec<EnumValue>,
    services: Vec<Service>,
    methods: Vec<Method>,
    files_by_name: HashMap<String, FileId>,
    symbols: HashMap<String, Symbol>,
    extensions: BTreeMap<(MessageId, i32), FieldId>,
    /// Names added since the first open checkpoint, newest last.
    added_symbols: Vec<String>,
    added_files: Vec<String>,
    added_extensions: Vec<(MessageId, i32)>,
    checkpoints: Vec<Checkpoint>,
}

impl DescriptorPool {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn find_file(&self, name: &str) -> Option<FileId> {
        self.files_by_name.get(name).copied()
    }

    pub fn find_symbol(&self, full_name: &str) -> Option<Symbol> {
        self.symbols.get(full_name).copied()
    }

    pub fn find_message(&self, full_name: &str) -> Option<MessageId> {
        match self.find_symbol(full_name) {
            Some(Symbol::Message(id)) => Some(id),
            _ => None,
        }
    }

    pub fn find_field_by_name(&self, message: MessageId, name: &str) -> Option<FieldId> {
        match self.find_symbol(&format!("{}.{name}", self[message].full_name)) {
            Some(Symbol::Field(id)) if !self[id].is_extension => Some(id),
            _ => None,
        }
    }

    pub fn find_oneof_by_name(&self, message: MessageId, name: &str) -> Option<OneofId> {
        match self.find_symbol(&format!("{}.{name}", self[message].full_name)) {
            Some(Symbol::Oneof(id)) => Some(id),
            _ => None,
        }
    }

    pub fn find_field_by_number(&self, message: MessageId, number: i32) -> Option<FieldId> {
        let node = &self[message];
        if number >= 1 && number <= node.sequential_field_limit {
            return Some(node.fields[number as usize - 1]);
        }
        let found = self[node.file].fields_by_number.get(&(message, number));
        found.copied().filter(|id| !self[*id].is_extension)
    }

    pub fn find_extension_by_number(&self, message: MessageId, number: i32) -> Option<FieldId> {
        self.extensions.get(&(message, number)).copied()
    }

    /// All extensions of a message, by number.
    pub fn extensions_of(&self, message: MessageId) -> impl Iterator<Item = FieldId> + '_ {
        self.extensions
            .range((message, i32::MIN)..=(message, i32::MAX))
            .map(|(_, id)| *id)
    }

    pub fn find_enum_value_by_name(&self, parent: EnumId, name: &str) -> Option<EnumValueId> {
        let node = &self[parent];
        let scope = &node.full_name[..node.full_name.len() - node.name.len()];
        match self.find_symbol(&format!("{scope}{name}")) {
            Some(Symbol::EnumValue(id)) if self[id].parent == parent => Some(id),
            _ => None,
        }
    }

    /// The first value with that number.
    pub fn find_enum_value_by_number(&self, parent: EnumId, number: i32) -> Option<EnumValueId> {
        let values = &self[parent].values;
        values.iter().copied().find(|id| self[*id].number == number)
    }

    pub fn is_extension_number(&self, message: MessageId, number: i32) -> bool {
        self.extension_range_of(message, number).is_some()
    }

    pub(crate) fn extension_range_of(
        &self,
        message: MessageId,
        number: i32,
    ) -> Option<&ExtensionRangeNode> {
        let ranges = &self[message].extension_ranges;
        ranges.iter().find(|r| r.start <= number && number < r.end)
    }

    pub fn is_map_entry(&self, message: MessageId) -> bool {
        let options = self[message].settings.options.as_ref();
        options.is_some_and(|o| o.map_entry == Some(true))
    }

    pub fn is_message_set(&self, message: MessageId) -> bool {
        let options = self[message].settings.options.as_ref();
        options.is_some_and(|o| o.message_set_wire_format == Some(true))
    }

    pub fn is_map(&self, field: FieldId) -> bool {
        let field = &self[field];
        field.kind() == FieldType::Message
            && field.message_type.is_some_and(|m| self.is_map_entry(m))
    }

    /// A oneof made for a proto3 `optional` field.
    pub fn is_synthetic(&self, oneof: OneofId) -> bool {
        match self[oneof].fields.as_slice() {
            [only] => self[*only].proto3_optional,
            _ => false,
        }
    }

    /// Whether the field looks like it was declared with group syntax, which
    /// text format prints with the name of the type.
    pub fn is_group_like(&self, field: FieldId) -> bool {
        let field = &self[field];
        if field.kind() != FieldType::Group {
            return false;
        }
        let Some(message) = field.message_type.map(|id| &self[id]) else {
            return false;
        };
        let scope = if field.is_extension {
            field.extension_scope
        } else {
            field.containing_type
        };
        field.name == message.name.to_ascii_lowercase()
            && message.file == field.file
            && message.containing_type == scope
    }

    /// Name of an enum value in JSON if it is set with the option
    /// `(pb.enumvalue.json).string`.
    pub fn json_name_of(&self, value: EnumValueId) -> Option<String> {
        let options = self[value].settings.options.as_ref()?;
        builtin::enum_value_json(&options.unknown_fields)?.string
    }

    /// An enum of a closed type, or any enum used by a file that treats enums
    /// as closed.
    pub fn is_enum_field_closed(&self, field: FieldId) -> bool {
        let field = &self[field];
        let Some(enum_type) = field.enum_type else {
            return false;
        };
        let cpp = &field.settings.features.unknown_fields;
        builtin::cpp_legacy_closed_enum(cpp) || self[enum_type].is_closed()
    }

    pub fn file_of(&self, symbol: Symbol) -> FileId {
        match symbol {
            Symbol::Message(id) => self[id].file,
            Symbol::Field(id) => self[id].file,
            Symbol::Oneof(id) => self[self[id].containing_type].file,
            Symbol::Enum(id) => self[id].file,
            Symbol::EnumValue(id) => self[self[id].parent].file,
            Symbol::Service(id) => self[id].file,
            Symbol::Method(id) => self[self[id].service].file,
            Symbol::Package(id) => id,
        }
    }

    pub fn file_of_element(&self, element: Element) -> FileId {
        match element {
            Element::File(id) => id,
            Element::Message(id) | Element::ExtensionRange(id, _) => self[id].file,
            Element::Enum(id) => self[id].file,
            Element::EnumValue(id) => self[self[id].parent].file,
            Element::Oneof(id) => self[self[id].containing_type].file,
            Element::Field(id) => self[id].file,
            Element::Service(id) => self[id].file,
            Element::Method(id) => self[self[id].service].file,
        }
    }

    /// Fields of a file whose numbers belong to the protobuf implementation.
    pub fn fields_with_reserved_numbers(&self, file: FileId) -> Vec<FieldId> {
        let reserved = FIRST_RESERVED_NUMBER..=LAST_RESERVED_NUMBER;
        let elements = self.elements(file).into_iter();
        let fields = elements.filter_map(|element| match element {
            Element::Field(id) => Some(id),
            _ => None,
        });
        fields
            .filter(|id| reserved.contains(&self[*id].number))
            .collect()
    }

    /// Everything declared in a file, parents before children.
    pub fn elements(&self, file: FileId) -> Vec<Element> {
        let mut out = vec![Element::File(file)];
        let node = &self[file];
        for message in &node.messages {
            self.message_elements(*message, &mut out);
        }
        for id in &node.enums {
            self.enum_elements(*id, &mut out);
        }
        out.extend(node.extensions.iter().map(|id| Element::Field(*id)));
        for id in &node.services {
            out.push(Element::Service(*id));
            out.extend(self[*id].methods.iter().map(|id| Element::Method(*id)));
        }
        out
    }

    fn message_elements(&self, id: MessageId, out: &mut Vec<Element>) {
        out.push(Element::Message(id));
        let node = &self[id];
        for id in &node.enums {
            self.enum_elements(*id, out);
        }
        out.extend(node.oneofs.iter().map(|id| Element::Oneof(*id)));
        out.extend(node.fields.iter().map(|id| Element::Field(*id)));
        for nested in &node.nested {
            self.message_elements(*nested, out);
        }
        out.extend(node.extensions.iter().map(|id| Element::Field(*id)));
        out.extend((0..node.extension_ranges.len()).map(|i| Element::ExtensionRange(id, i)));
    }

    fn enum_elements(&self, id: EnumId, out: &mut Vec<Element>) {
        out.push(Element::Enum(id));
        out.extend(self[id].values.iter().map(|id| Element::EnumValue(*id)));
    }

    /// Path of an element in `FileDescriptorProto`.
    pub fn path_of(&self, element: Element) -> Vec<i32> {
        match element {
            Element::File(_) => Vec::new(),
            Element::Message(id) => self[id].path.clone(),
            Element::Enum(id) => self[id].path.clone(),
            Element::EnumValue(id) => self[id].path.clone(),
            Element::Oneof(id) => self[id].path.clone(),
            Element::Field(id) => self[id].path.clone(),
            Element::ExtensionRange(id, i) => {
                let mut path = self[id].path.clone();
                path.extend([5, i as i32]);
                path
            }
            Element::Service(id) => self[id].path.clone(),
            Element::Method(id) => self[id].path.clone(),
        }
    }

    pub fn features_of(&self, element: Element) -> &Arc<FeatureSet> {
        with_settings!(self, element, settings => &settings.features)
    }

    /// Features and options set on an element, as type name and bytes.
    pub(crate) fn settings_bytes(&self, element: Element) -> Vec<(&'static str, Vec<u8>)> {
        with_settings!(self, element, settings => settings.to_named_bytes())
    }

    /// The options of an element as they appear in descriptors, as type name
    /// and bytes.
    pub fn options_bytes(&self, element: Element) -> Option<(&'static str, Vec<u8>)> {
        with_settings!(self, element, settings => named_options(settings))
    }

    /// The extension with that full name.
    pub fn find_extension(&self, full_name: &str) -> Option<FieldId> {
        match self.find_symbol(full_name) {
            Some(Symbol::Field(id)) if self[id].is_extension => Some(id),
            _ => None,
        }
    }

    // Changes made while building a file.

    pub(crate) fn add_file_name(&mut self, id: FileId) {
        let name = self[id].name.clone();
        self.files_by_name.insert(name.clone(), id);
        self.added_files.push(name);
    }

    /// False when the name is taken.
    pub(crate) fn add_symbol(&mut self, full_name: &str, symbol: Symbol) -> bool {
        if self.symbols.contains_key(full_name) {
            return false;
        }
        self.symbols.insert(full_name.to_string(), symbol);
        self.added_symbols.push(full_name.to_string());
        true
    }

    /// False when the number is taken by another extension.
    pub(crate) fn add_extension(&mut self, message: MessageId, id: FieldId) -> bool {
        let key = (message, self[id].number);
        if self.extensions.contains_key(&key) {
            return false;
        }
        self.extensions.insert(key, id);
        self.added_extensions.push(key);
        true
    }

    /// Whether a prefix of the name is a type, so that everything in it is
    /// known already.
    pub(crate) fn is_nested_in_known_type(&self, name: &str) -> bool {
        for (pos, _) in name.match_indices('.') {
            match self.find_symbol(&name[..pos]) {
                None => return false,
                Some(symbol) if !symbol.is_package() => return true,
                Some(_) => {}
            }
        }
        false
    }

    pub(crate) fn add_checkpoint(&mut self) {
        let checkpoint = Checkpoint {
            arenas: self.arena_sizes(),
            symbols: self.added_symbols.len(),
            files: self.added_files.len(),
            extensions: self.added_extensions.len(),
        };
        self.checkpoints.push(checkpoint);
    }

    /// Keeps what was added since the last checkpoint.
    pub(crate) fn clear_last_checkpoint(&mut self) {
        self.checkpoints.pop();
        if self.checkpoints.is_empty() {
            self.added_symbols.clear();
            self.added_files.clear();
            self.added_extensions.clear();
        }
    }

    pub(crate) fn rollback_to_last_checkpoint(&mut self) {
        let Some(checkpoint) = self.checkpoints.pop() else {
            return;
        };
        for name in self.added_symbols.drain(checkpoint.symbols..) {
            self.symbols.remove(&name);
        }
        for name in self.added_files.drain(checkpoint.files..) {
            self.files_by_name.remove(&name);
        }
        for key in self.added_extensions.drain(checkpoint.extensions..) {
            self.extensions.remove(&key);
        }
        self.truncate_arenas(checkpoint.arenas);
    }
}
