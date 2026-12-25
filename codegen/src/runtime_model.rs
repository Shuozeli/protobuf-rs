//! What the runtime backend needs to know about messages, enums and fields,
//! with the names and types that they have in Rust.

use std::collections::{HashMap, HashSet};

use heck::{ToShoutySnakeCase, ToSnakeCase, ToUpperCamelCase};
use protoc_rs_analyzer::pool::{
    DefaultValue, DescriptorPool, Element, EnumId, EnumValueId, FieldId, FileId, MessageId,
    OneofId, Symbol,
};
use protoc_rs_schema::FieldType;

/// The type of a value in messages and in views, without `Option` or `Vec`.
pub(crate) struct ValueType {
    /// Type in `protoc_rs_runtime::codec` for messages.
    pub codec: String,
    /// Type in `protoc_rs_runtime::codec` for views.
    pub view_codec: String,
    pub owned: String,
    pub view: String,
    conversion: Conversion,
}

/// How a value of a view turns into one that owns its data.
#[derive(Clone, Copy)]
enum Conversion {
    None,
    String,
    Bytes,
    Message,
    BoxedMessage,
}

impl ValueType {
    fn copied(codec: &str, rust_type: &str) -> Self {
        let codec = format!("protoc_rs_runtime::codec::{codec}");
        Self {
            view_codec: codec.clone(),
            codec,
            owned: rust_type.to_string(),
            view: rust_type.to_string(),
            conversion: Conversion::None,
        }
    }

    /// The value on the heap, for messages that may contain themselves.
    pub fn boxed(self) -> Self {
        if !matches!(self.conversion, Conversion::Message) {
            return self;
        }
        Self {
            codec: format!("protoc_rs_runtime::codec::Boxed<{}>", self.codec),
            view_codec: format!("protoc_rs_runtime::codec::BoxedView<{}>", self.view_codec),
            owned: format!("::std::boxed::Box<{}>", self.owned),
            view: format!("::std::boxed::Box<{}>", self.view),
            conversion: Conversion::BoxedMessage,
        }
    }

    /// Whether values are the same in messages and views.
    pub fn is_same_in_views(&self) -> bool {
        matches!(self.conversion, Conversion::None)
    }

    /// Expression that turns the value `v` of a view into an owned one.
    pub fn to_owned(&self, v: &str) -> String {
        match self.conversion {
            Conversion::None => v.to_string(),
            Conversion::String => format!("{v}.to_string()"),
            Conversion::Bytes => format!("{v}.to_vec()"),
            Conversion::Message => format!("{v}.into()"),
            Conversion::BoxedMessage => format!("::std::boxed::Box::new((*{v}).into())"),
        }
    }
}

/// How a field keeps its values.
pub(crate) enum Shape {
    /// The value, which does not say whether it is set.
    Implicit,
    /// `Option`
    Optional,
    /// `MessageField`
    Message,
    /// `Vec`
    Repeated { is_packed: bool },
    /// `BTreeMap`, or `Vec` of pairs in views.
    Map { key: ValueType },
}

pub(crate) struct Field {
    pub number: i32,
    pub rust_name: String,
    pub proto_name: String,
    pub json_name: String,
    pub shape: Shape,
    /// Type of the values. Those of maps, for maps.
    pub value: ValueType,
    pub is_required: bool,
    /// Whether the values are messages that can lack required fields.
    pub has_required_inside: bool,
    /// The default if the schema has one.
    pub default_value: Option<DefaultExpression>,
}

/// A default that the schema sets.
pub(crate) struct DefaultExpression {
    pub owned: String,
    /// Type and value of a reference to it, for types that are not copied.
    pub borrowed: Option<(&'static str, String)>,
}

/// A oneof that is in the source, unlike those for `optional` in proto3.
pub(crate) struct Oneof {
    pub rust_name: String,
    /// Name of the enum, which is in the module of the message.
    pub type_name: String,
    pub view_name: String,
    pub fields: Vec<OneofField>,
}

pub(crate) struct OneofField {
    /// Name of the variant.
    pub variant: String,
    pub field: Field,
    /// The type of the value as seen from the module of the message, which
    /// has the enum.
    pub definition: ValueType,
}

pub(crate) struct Message {
    pub rust_name: String,
    pub view_name: String,
    pub full_name: String,
    /// Module of the types inside of the message.
    pub module: String,
    pub fields: Vec<Field>,
    pub oneofs: Vec<Oneof>,
}

pub(crate) struct Extension {
    /// Name of the constant.
    pub rust_name: String,
    pub full_name: String,
    /// Full name of the message it belongs to.
    pub extendee: String,
    pub field: Field,
}

pub(crate) struct EnumVariant {
    pub rust_name: String,
    pub number: i32,
    /// The name in the source, and then the other names of the same number.
    pub proto_names: Vec<String>,
    /// Names that are only for JSON, in the order of `proto_names`.
    pub json_names: Vec<String>,
}

pub(crate) struct Model<'p> {
    pub pool: &'p DescriptorPool,
    /// Messages with required fields, also in the messages of their fields.
    with_required_fields: HashSet<MessageId>,
    view_names: HashMap<MessageId, String>,
}

impl<'p> Model<'p> {
    pub fn new(pool: &'p DescriptorPool, files: &[FileId], messages: &[MessageId]) -> Self {
        let mut model = Self {
            pool,
            with_required_fields: HashSet::new(),
            view_names: view_names(pool, files, messages),
        };
        loop {
            let count = model.with_required_fields.len();
            for message in messages {
                if model.has_new_required_field(*message) {
                    model.with_required_fields.insert(*message);
                }
            }
            if model.with_required_fields.len() == count {
                return model;
            }
        }
    }

    fn has_new_required_field(&self, message: MessageId) -> bool {
        let mut fields = self.pool[message].fields.iter();
        fields.any(|field| self.pool[*field].is_required() || self.has_required_inside(*field))
    }

    fn has_required_inside(&self, field: FieldId) -> bool {
        let message = self.pool[field].message_type;
        message.is_some_and(|message| self.with_required_fields.contains(&message))
    }

    pub fn has_required_fields(&self, message: MessageId) -> bool {
        self.with_required_fields.contains(&message)
    }

    fn package(&self, file: FileId) -> &str {
        &self.pool[file].package
    }

    /// Modules of the messages around a type.
    pub fn modules(&self, containing_type: Option<MessageId>) -> Vec<String> {
        let mut modules = Vec::new();
        let mut next = containing_type;
        while let Some(message) = next {
            modules.push(to_snake(&self.pool[message].name));
            next = self.pool[message].containing_type;
        }
        modules.reverse();
        modules
    }

    /// Path of a type. Each package is a module inside of the one of its parent
    /// package, so that `a.b.C` is `super::super::a::b::C` in another package
    /// with two parts. The path starts at the module of the message `scope`, or from the top
    /// of its package.
    fn path(
        &self,
        full_name: &str,
        file: FileId,
        containing_type: Option<MessageId>,
        from: &Scope,
    ) -> String {
        let mut target = self.modules(containing_type);
        let mut scope = self.modules(from.message);
        if self.package(file) != self.package(from.file) {
            target.splice(..0, package_modules(self.package(file)));
            scope.splice(..0, package_modules(self.package(from.file)));
        }
        let pairs = target.iter().zip(&scope);
        let common = pairs.take_while(|(a, b)| a == b).count();
        let mut path = vec!["super".to_string(); scope.len() - common];
        path.extend_from_slice(&target[common..]);
        let name = full_name.rsplit('.').next().unwrap_or(full_name);
        path.push(to_upper_camel(name));
        path.join("::")
    }

    /// Path of the message with that full name, which may start with a dot.
    pub fn path_of_name(&self, full_name: &str, file: FileId) -> String {
        let name = full_name.trim_start_matches('.');
        let from = Scope {
            file,
            message: None,
        };
        match self.pool.find_symbol(name) {
            Some(Symbol::Message(id)) => self.message_path(id, &from),
            _ => to_upper_camel(name),
        }
    }

    pub fn message_path(&self, message: MessageId, from: &Scope) -> String {
        let node = &self.pool[message];
        self.path(&node.full_name, node.file, node.containing_type, from)
    }

    fn enum_path(&self, id: EnumId, from: &Scope) -> String {
        let node = &self.pool[id];
        self.path(&node.full_name, node.file, node.containing_type, from)
    }

    fn value_type(&self, field: FieldId, from: &Scope) -> ValueType {
        let node = &self.pool[field];
        let copied = ValueType::copied;
        match node.kind() {
            FieldType::Double => copied("Double", "f64"),
            FieldType::Float => copied("Float", "f32"),
            FieldType::Int64 => copied("Int64", "i64"),
            FieldType::Uint64 => copied("Uint64", "u64"),
            FieldType::Int32 => copied("Int32", "i32"),
            FieldType::Fixed64 => copied("Fixed64", "u64"),
            FieldType::Fixed32 => copied("Fixed32", "u32"),
            FieldType::Bool => copied("Bool", "bool"),
            FieldType::Uint32 => copied("Uint32", "u32"),
            FieldType::Sfixed32 => copied("Sfixed32", "i32"),
            FieldType::Sfixed64 => copied("Sfixed64", "i64"),
            FieldType::Sint32 => copied("Sint32", "i32"),
            FieldType::Sint64 => copied("Sint64", "i64"),
            FieldType::String => ValueType {
                view_codec: "protoc_rs_runtime::codec::StrRef".to_string(),
                view: "&'a str".to_string(),
                conversion: Conversion::String,
                ..copied("Str", "::std::string::String")
            },
            FieldType::Bytes => ValueType {
                view_codec: "protoc_rs_runtime::codec::BytesRef".to_string(),
                view: "&'a [u8]".to_string(),
                conversion: Conversion::Bytes,
                ..copied("Bytes", "::std::vec::Vec<u8>")
            },
            FieldType::Enum => {
                let id = node.enum_type.expect("fields of finished files are linked");
                let path = self.enum_path(id, from);
                let codec = if self.pool[id].is_closed() {
                    "ClosedEnum"
                } else {
                    "OpenEnum"
                };
                copied(
                    &format!("{codec}<{path}>"),
                    &format!("protoc_rs_runtime::EnumValue<{path}>"),
                )
            }
            kind @ (FieldType::Message | FieldType::Group) => {
                let id = node
                    .message_type
                    .expect("fields of finished files are linked");
                let path = self.message_path(id, from);
                let module_end = path.rfind("::").map_or(0, |start| start + 2);
                let view = format!("{}{}", &path[..module_end], self.view_names[&id]);
                let codec = if kind == FieldType::Group {
                    "Group"
                } else {
                    "Delimited"
                };
                ValueType {
                    view_codec: format!("protoc_rs_runtime::codec::{codec}View<{view}<'a>>"),
                    view: format!("{view}<'a>"),
                    conversion: Conversion::Message,
                    ..copied(&format!("{codec}<{path}>"), &path)
                }
            }
        }
    }

    fn field(&self, id: FieldId, rust_name: String, from: &Scope) -> Field {
        let node = &self.pool[id];
        let mut value_field = id;
        let shape = if self.pool.is_map(id) {
            let entry = node.message_type.expect("maps have an entry type");
            let [key, value] = self.pool[entry].fields[..] else {
                unreachable!("map entries have two fields");
            };
            value_field = value;
            let key = self.value_type(key, from);
            Shape::Map { key }
        } else if node.is_repeated() {
            let is_packed = node.is_packed();
            Shape::Repeated { is_packed }
        } else if node.message_type.is_some() {
            Shape::Message
        } else if node.has_presence() {
            Shape::Optional
        } else {
            Shape::Implicit
        };
        Field {
            number: node.number,
            rust_name,
            proto_name: node.name.clone(),
            json_name: node.json_name.clone(),
            shape,
            value: self.value_type(value_field, from),
            is_required: node.is_required(),
            has_required_inside: self.has_required_inside(value_field),
            default_value: self.default_value(id, from),
        }
    }

    fn default_value(&self, field: FieldId, from: &Scope) -> Option<DefaultExpression> {
        let node = &self.pool[field];
        if !node.has_default_value {
            return None;
        }
        let owned = match &node.default_value {
            DefaultValue::Int32(value) => format!("{value}i32"),
            DefaultValue::Int64(value) => format!("{value}i64"),
            DefaultValue::Uint32(value) => format!("{value}u32"),
            DefaultValue::Uint64(value) => format!("{value}u64"),
            DefaultValue::Float(value) => float(format!("{value:?}"), "f32"),
            DefaultValue::Double(value) => float(format!("{value:?}"), "f64"),
            DefaultValue::Bool(value) => value.to_string(),
            DefaultValue::Enum(value) => self.enum_value(*value, from),
            DefaultValue::String(bytes) if node.kind() == FieldType::String => {
                let text = format!("{:?}", String::from_utf8_lossy(bytes));
                return Some(DefaultExpression {
                    owned: format!("::std::string::String::from({text})"),
                    borrowed: Some(("&str", text)),
                });
            }
            DefaultValue::String(bytes) => {
                let literal = format!("b\"{}\"", bytes.escape_ascii());
                return Some(DefaultExpression {
                    owned: format!("{literal}.to_vec()"),
                    borrowed: Some(("&[u8]", literal)),
                });
            }
            DefaultValue::Unset => return None,
        };
        Some(DefaultExpression {
            owned,
            borrowed: None,
        })
    }

    fn enum_value(&self, value: EnumValueId, from: &Scope) -> String {
        let value = &self.pool[value];
        let path = self.enum_path(value.parent, from);
        let variants = self.variants(value.parent);
        let mut variants = variants.into_iter();
        let variant = variants.find(|variant| variant.number == value.number);
        let variant = variant.map(|variant| variant.rust_name).unwrap_or_default();
        format!("protoc_rs_runtime::EnumValue::Known({path}::{variant})")
    }

    pub fn message(&self, id: MessageId) -> Message {
        let node = &self.pool[id];
        let scope = Scope {
            file: node.file,
            message: node.containing_type,
        };
        let is_in_oneof = |field: &FieldId| {
            let oneof = self.pool[*field].containing_oneof;
            oneof.is_some_and(|oneof| !self.pool.is_synthetic(oneof))
        };
        let is_member = |oneof: &OneofId| !self.pool.is_synthetic(*oneof);
        let oneofs: Vec<OneofId> = node.oneofs.iter().copied().filter(is_member).collect();
        let fields = node.fields.iter().copied();
        let fields: Vec<FieldId> = fields.filter(|field| !is_in_oneof(field)).collect();

        let names = fields.iter().map(|field| &self.pool[*field].name);
        let names = names.chain(oneofs.iter().map(|oneof| &self.pool[*oneof].name));
        let mut names = unique_names(names.map(|name| to_snake(name)));
        let oneof_names = names.split_off(fields.len());
        let fields = fields.into_iter().zip(names);

        let types = node.nested.iter().map(|id| &self.pool[*id].name);
        let types = types.chain(node.enums.iter().map(|id| &self.pool[*id].name));
        let types: HashSet<String> = types.map(|name| to_upper_camel(name)).collect();
        let oneofs = oneofs.into_iter().zip(oneof_names);
        let oneofs = oneofs.map(|(id, rust_name)| {
            let mut type_name = to_upper_camel(&self.pool[id].name);
            if types.contains(&type_name) {
                type_name.push_str("Oneof");
            }
            let mut view_name = format!("{type_name}View");
            while types.contains(&view_name) {
                view_name.insert_str(type_name.len(), "Borrowed");
            }
            Oneof {
                rust_name,
                type_name,
                view_name,
                fields: self.oneof_fields(id, &scope),
            }
        });
        Message {
            rust_name: to_upper_camel(&node.name),
            view_name: self.view_names[&id].clone(),
            full_name: node.full_name.clone(),
            module: to_snake(&node.name),
            fields: fields
                .map(|(id, name)| self.field(id, name, &scope))
                .collect(),
            oneofs: oneofs.collect(),
        }
    }

    fn oneof_fields(&self, oneof: OneofId, scope: &Scope) -> Vec<OneofField> {
        let node = &self.pool[oneof];
        let module = Scope {
            file: scope.file,
            message: Some(node.containing_type),
        };
        let names = node.fields.iter().map(|field| &self.pool[*field].name);
        let names = unique_names(names.map(|name| to_upper_camel(name)));
        let fields = node.fields.iter().zip(names);
        let fields = fields.map(|(id, variant)| {
            let mut field = self.field(*id, String::new(), scope);
            field.value = field.value.boxed();
            OneofField {
                variant,
                field,
                definition: self.value_type(*id, &module).boxed(),
            }
        });
        fields.collect()
    }

    /// An extension as seen from the message it is declared in.
    pub fn extension(&self, id: FieldId) -> Extension {
        let node = &self.pool[id];
        let from = Scope {
            file: node.file,
            message: node.extension_scope,
        };
        let extendee = node
            .containing_type
            .expect("extensions belong to a message");
        Extension {
            rust_name: node.name.to_shouty_snake_case(),
            full_name: node.full_name.clone(),
            extendee: self.pool[extendee].full_name.clone(),
            field: self.field(id, String::new(), &from),
        }
    }

    /// The values of an enum, with one variant for all names of a number.
    pub fn variants(&self, id: EnumId) -> Vec<EnumVariant> {
        let node = &self.pool[id];
        let mut variants: Vec<EnumVariant> = Vec::new();
        let mut positions = HashMap::new();
        for id in &node.values {
            let value = &self.pool[*id];
            let position = *positions.entry(value.number).or_insert(variants.len());
            let json_name = self.pool.json_name_of(*id);
            if let Some(variant) = variants.get_mut(position) {
                variant.proto_names.push(value.name.clone());
                variant.json_names.extend(json_name);
                continue;
            }
            variants.push(EnumVariant {
                rust_name: to_upper_camel(&strip_enum_prefix(&node.name, &value.name)),
                number: value.number,
                proto_names: vec![value.name.clone()],
                json_names: json_name.into_iter().collect(),
            });
        }
        let names = variants.iter().map(|variant| variant.rust_name.clone());
        let names = unique_names(names);
        for (variant, name) in variants.iter_mut().zip(names) {
            variant.rust_name = name;
        }
        variants
    }
}

/// Names of the views of the messages: `PersonView`, or another name if a type
/// next to the message is called like that.
fn view_names(
    pool: &DescriptorPool,
    files: &[FileId],
    messages: &[MessageId],
) -> HashMap<MessageId, String> {
    // Types share a module if they have the same package and outer message.
    let mut used: HashSet<(&str, Option<MessageId>, String)> = HashSet::new();
    for file in files {
        for element in pool.elements(*file) {
            let (outer, name) = match element {
                Element::Message(id) => (pool[id].containing_type, &pool[id].name),
                Element::Enum(id) => (pool[id].containing_type, &pool[id].name),
                Element::Oneof(id) => (Some(pool[id].containing_type), &pool[id].name),
                _ => continue,
            };
            used.insert((&pool[*file].package, outer, to_upper_camel(name)));
        }
    }
    let names = messages.iter().map(|id| {
        let node = &pool[*id];
        let name = to_upper_camel(&node.name);
        let mut view = (
            pool[node.file].package.as_str(),
            node.containing_type,
            format!("{name}View"),
        );
        while used.contains(&view) {
            view.2.insert_str(name.len(), "Borrowed");
        }
        used.insert(view.clone());
        (*id, view.2)
    });
    names.collect()
}

fn package_modules(package: &str) -> impl Iterator<Item = String> + '_ {
    let parts = package.split('.').filter(|part| !part.is_empty());
    parts.map(to_snake)
}

/// Where a type is used: a file, and the message whose module it is in.
pub(crate) struct Scope {
    pub file: FileId,
    pub message: Option<MessageId>,
}

/// A literal, or the name of the constant for values that have none.
fn float(text: String, rust_type: &str) -> String {
    match text.as_str() {
        "inf" => format!("{rust_type}::INFINITY"),
        "-inf" => format!("{rust_type}::NEG_INFINITY"),
        "NaN" => format!("{rust_type}::NAN"),
        _ => format!("{text}{rust_type}"),
    }
}

/// Adds numbers to names that are the same in Rust, such as `fooBar` and
/// `foo_bar`.
fn unique_names(names: impl Iterator<Item = String>) -> Vec<String> {
    let names: Vec<String> = names.collect();
    let mut used: HashSet<String> = names.iter().cloned().collect();
    let mut seen = HashSet::new();
    let unique = names.into_iter().map(|name| {
        if seen.insert(name.clone()) {
            return name;
        }
        let mut numbered = (2..).map(|i| format!("{name}_{i}"));
        let unused = numbered.find(|name| used.insert(name.clone()));
        unused.unwrap_or(name)
    });
    unique.collect()
}

/// Name of a field, module or function. Keywords are escaped.
pub(crate) fn to_snake(name: &str) -> String {
    let name = name.to_snake_case();
    match name.as_str() {
        "" => "_unnamed".to_string(),
        "self" | "super" | "crate" => format!("{name}_"),
        _ if name.starts_with(|c: char| c.is_ascii_digit()) => format!("_{name}"),
        "as" | "break" | "const" | "continue" | "else" | "enum" | "extern" | "false" | "fn"
        | "for" | "if" | "impl" | "in" | "let" | "loop" | "match" | "mod" | "move" | "mut"
        | "pub" | "ref" | "return" | "static" | "struct" | "trait" | "true" | "type" | "unsafe"
        | "use" | "where" | "while" | "async" | "await" | "dyn" | "abstract" | "become" | "box"
        | "do" | "final" | "gen" | "macro" | "override" | "priv" | "typeof" | "unsized"
        | "virtual" | "yield" | "try" => format!("r#{name}"),
        _ => name,
    }
}

pub(crate) fn to_upper_camel(name: &str) -> String {
    let name = name.to_upper_camel_case();
    match name.as_str() {
        "" => "Unknown".to_string(),
        "Self" => "Self_".to_string(),
        _ if name.starts_with(|c: char| c.is_ascii_digit()) => format!("_{name}"),
        _ => name,
    }
}

/// `ACTIVE` for `STATUS_ACTIVE` in the enum `Status`.
fn strip_enum_prefix(enum_name: &str, value_name: &str) -> String {
    let prefix = format!("{}_", enum_name.to_shouty_snake_case());
    let stripped = value_name.strip_prefix(&prefix);
    let stripped = stripped.filter(|name| !name.is_empty());
    stripped.unwrap_or(value_name).to_string()
}
