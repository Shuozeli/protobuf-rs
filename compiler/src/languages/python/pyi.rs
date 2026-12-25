//! Writes `_pb2.pyi` files, which have the types of a module for type checkers.

use std::collections::{HashMap, HashSet};

use crate::analyzer::pool::{
    DescriptorPool, Enum, EnumId, Field, FieldId, File, FileId, Message, MessageId, ValueKind,
};
use crate::generator::{parse_parameter, Printer};
use crate::schema::FieldType;

use crate::languages::python::names::{
    class_name, contains_keyword, has_generic_services, import_statement, is_keyword, module_name,
};
use crate::languages::python::{unknown_option, ANNOTATE_CODE, STRIP_NONFUNCTIONAL_CODEGEN};

#[derive(Default)]
pub struct Options {
    /// Used instead of the name of the module.
    pub file_name: Option<String>,
    pub strips_nonfunctional_codegen: bool,
}

impl Options {
    pub fn parse(parameter: &str) -> Result<Self, String> {
        let mut options = Self::default();
        for (key, _) in parse_parameter(parameter) {
            match key.as_str() {
                ANNOTATE_CODE => {}
                STRIP_NONFUNCTIONAL_CODEGEN => options.strips_nonfunctional_codegen = true,
                _ if key.ends_with(".pyi") => options.file_name = Some(key),
                _ => return Err(unknown_option(&key)),
            }
        }
        Ok(options)
    }
}

pub fn generate(pool: &DescriptorPool, file: FileId, options: &Options) -> String {
    let mut stub = Stub {
        pool,
        id: file,
        file: &pool[file],
        aliases: HashMap::new(),
        printer: Printer::with_spaces_per_indent(4),
    };
    stub.write(options);
    stub.printer.into_string()
}

/// Whether the runtime has a base class with more methods for a type.
fn has_well_known_base(full_name: &str) -> bool {
    matches!(
        full_name,
        "google.protobuf.Any"
            | "google.protobuf.Duration"
            | "google.protobuf.FieldMask"
            | "google.protobuf.ListValue"
            | "google.protobuf.Struct"
            | "google.protobuf.Timestamp"
    )
}

/// The type of the standard library that can be used to set a message field.
fn datetime_type(message: &Message) -> Option<&'static str> {
    match message.full_name.as_str() {
        "google.protobuf.Timestamp" => Some("datetime.datetime"),
        "google.protobuf.Duration" => Some("datetime.timedelta"),
        _ => None,
    }
}

/// Features only for C++ and Java have no effect in Python.
fn is_feature_file(file: &File) -> bool {
    matches!(
        file.name.as_str(),
        "google/protobuf/cpp_features.proto" | "google/protobuf/java_features.proto"
    )
}

fn number_constant(field: &Field) -> String {
    format!("{}_FIELD_NUMBER", field.name.to_ascii_uppercase())
}

/// Which modules and types the messages of a file need.
#[derive(Default)]
struct Imports {
    containers: bool,
    enum_type_wrapper: bool,
    python_message: bool,
    well_known_types: bool,
    datetime: bool,
    iterable: bool,
    mapping: bool,
    any: bool,
    optional: bool,
    union: bool,
}

impl Imports {
    fn add_message(&mut self, pool: &DescriptorPool, message: &Message) {
        self.python_message |= !message.extension_ranges.is_empty();
        self.enum_type_wrapper |= !message.enums.is_empty();
        self.well_known_types |= has_well_known_base(&message.full_name);
        for id in &message.fields {
            if !is_keyword(&pool[*id].name) {
                self.add_field(pool, *id);
            }
        }
        for id in &message.nested {
            if !pool.is_map_entry(*id) {
                self.add_message(pool, &pool[*id]);
            }
        }
    }

    fn add_field(&mut self, pool: &DescriptorPool, id: FieldId) {
        let field = &pool[id];
        self.optional = true;
        self.containers |= field.is_repeated();
        let map_value = map_entry(pool, id).map(|(_, value)| value);
        if map_value.is_some() {
            self.mapping = true;
        } else {
            self.iterable |= field.is_repeated();
        }
        let value = map_value.unwrap_or(field);
        match value.value_kind() {
            ValueKind::Message => {
                self.union = true;
                if map_value.is_none() {
                    self.mapping = true;
                    self.any = true;
                }
                let message = value.message_type.map(|id| &pool[id]);
                self.datetime |= message.and_then(datetime_type).is_some();
            }
            ValueKind::Enum => self.union = true,
            _ => {}
        }
    }
}

/// Key and value of a map field.
fn map_entry(pool: &DescriptorPool, field: FieldId) -> Option<(&Field, &Field)> {
    let entry = pool[field].message_type.filter(|_| pool.is_map(field))?;
    match pool[entry].fields.as_slice() {
        [key, value] => Some((&pool[*key], &pool[*value])),
        _ => None,
    }
}

struct Stub<'a> {
    pool: &'a DescriptorPool,
    id: FileId,
    file: &'a File,
    /// What the imported modules are called.
    aliases: HashMap<FileId, String>,
    printer: Printer,
}

impl<'a> Stub<'a> {
    fn write(&mut self, options: &Options) {
        self.write_imports(options);
        self.printer
            .print(&[], "DESCRIPTOR: _descriptor.FileDescriptor\n");
        for file in self.public_dependencies(self.file) {
            let file = &self.pool[file];
            self.write_extensions(&file.extensions, "int");
            self.write_values_of(&file.enums);
        }
        for id in &self.file.enums {
            self.printer.print(&[], "\n");
            self.write_enum(*id);
        }
        self.write_values_of(&self.file.enums);
        self.write_extensions(&self.file.extensions, "int");
        for id in &self.file.messages {
            self.printer.print(&[], "\n");
            self.write_message(*id);
        }
        if has_generic_services(self.file) {
            for id in &self.file.services {
                self.printer.print(
                    &[("name", &self.pool[*id].name)],
                    "\n\
                     class $name$(_service.service): ...\n\
                     \n\
                     class $name$_Stub($name$): ...\n",
                );
            }
        }
    }

    fn public_dependencies(&self, file: &'a File) -> impl Iterator<Item = FileId> + 'a {
        let indexes = file.public_dependencies.iter();
        indexes.map(|index| file.dependencies[*index as usize])
    }

    fn write_imports(&mut self, options: &Options) {
        let mut imports = Imports {
            enum_type_wrapper: !self.file.enums.is_empty(),
            ..Default::default()
        };
        for id in &self.file.messages {
            imports.add_message(self.pool, &self.pool[*id]);
        }
        if imports.datetime {
            self.printer.print(&[], "import datetime\n\n");
        }
        self.write_dependencies(options);
        self.write_runtime_imports(&imports);
        for file in self.public_dependencies(self.file) {
            let file = &self.pool[file];
            let module = module_name(file);
            let messages = file.messages.iter().map(|id| &self.pool[*id].name);
            let enums = file.enums.iter().map(|id| &self.pool[*id].name);
            for name in messages.chain(enums) {
                self.printer.print(
                    &[("module", &module), ("name", name)],
                    "from $module$ import $name$ as $name$\n",
                );
            }
        }
        self.printer.print(&[], "\n");
    }

    fn write_dependencies(&mut self, options: &Options) {
        let mut files = Vec::new();
        for id in &self.file.dependencies {
            let file = &self.pool[*id];
            if !(options.strips_nonfunctional_codegen && is_feature_file(file)) {
                files.push(*id);
                files.extend(self.public_dependencies(file));
            }
        }
        let mut used_aliases = HashSet::new();
        let mut has_importlib = false;
        for id in files {
            let module = module_name(&self.pool[id]);
            let mut alias = default_alias(&module);
            while used_aliases.contains(&alias) {
                alias.push_str("_1");
            }
            if contains_keyword(&module) {
                if !has_importlib {
                    self.printer.print(&[], "import importlib\n");
                    has_importlib = true;
                }
                self.printer.print(
                    &[("alias", &alias), ("name", &module)],
                    "$alias$ = importlib.import_module('$name$')\n",
                );
            } else {
                self.printer.print(
                    &[("statement", &import_statement(&module)), ("alias", &alias)],
                    "$statement$ as $alias$\n",
                );
                self.aliases.insert(id, alias.clone());
                used_aliases.insert(alias);
            }
        }
    }

    fn write_runtime_imports(&mut self, imports: &Imports) {
        let internal = [
            (imports.containers, "containers"),
            (imports.enum_type_wrapper, "enum_type_wrapper"),
            (imports.python_message, "python_message"),
            (imports.well_known_types, "well_known_types"),
        ];
        let public = [
            (true, "descriptor"),
            (!self.file.messages.is_empty(), "message"),
            (has_generic_services(self.file), "service"),
        ];
        let internal = internal.map(|module| ("google.protobuf.internal", module));
        let public = public.map(|module| ("google.protobuf", module));
        for (package, (is_used, name)) in internal.into_iter().chain(public) {
            if is_used {
                self.printer.print(
                    &[("package", package), ("name", name)],
                    "from $package$ import $name$ as _$name$\n",
                );
            }
        }
        let collections = [(imports.iterable, "Iterable"), (imports.mapping, "Mapping")];
        self.write_type_imports("collections.abc", &collections);
        let typing = [
            (imports.any, "Any"),
            (true, "ClassVar"),
            (imports.optional, "Optional"),
            (imports.union, "Union"),
        ];
        self.write_type_imports("typing", &typing);
    }

    fn write_type_imports(&mut self, module: &str, types: &[(bool, &str)]) {
        let used = types.iter().filter(|(is_used, _)| *is_used);
        let used: Vec<String> = used.map(|(_, name)| format!("{name} as _{name}")).collect();
        if !used.is_empty() {
            self.printer.print(
                &[("module", module), ("types", &used.join(", "))],
                "from $module$ import $types$\n",
            );
        }
    }

    /// An expression for the class of a type.
    fn type_name(&self, name: &str, parent: Option<MessageId>, file: FileId) -> String {
        let name = class_name(self.pool, name, parent);
        if file == self.id {
            return name;
        }
        match self.aliases.get(&file) {
            Some(alias) => format!("{alias}.{name}"),
            None => format!("{}.{name}", default_alias(&module_name(&self.pool[file]))),
        }
    }

    fn enum_name(&self, node: &Enum) -> String {
        self.type_name(&node.name, node.containing_type, node.file)
    }

    /// Type of the values of a field in a message.
    fn value_type(&self, field: &Field, message: &Message) -> String {
        match field.value_kind() {
            ValueKind::Int32 | ValueKind::Uint32 | ValueKind::Int64 | ValueKind::Uint64 => {
                "int".to_string()
            }
            ValueKind::Double | ValueKind::Float => "float".to_string(),
            ValueKind::Bool => "bool".to_string(),
            ValueKind::String if field.kind() == FieldType::String => "str".to_string(),
            ValueKind::String => "bytes".to_string(),
            ValueKind::Enum => {
                let node = field.enum_type.map(|id| self.enum_name(&self.pool[id]));
                node.unwrap_or_default()
            }
            ValueKind::Message => {
                let node = field.message_type.map(|id| &self.pool[id]);
                let name = node.map(|m| self.type_name(&m.name, m.containing_type, m.file));
                let name = name.unwrap_or_default();
                // The class around the field would hide the type.
                if message.containing_type.is_some() && name == message.name {
                    format!("{}.{name}", module_name(&self.pool[field.file]))
                } else {
                    name
                }
            }
        }
    }

    fn write_enum(&mut self, id: EnumId) {
        let node = &self.pool[id];
        self.printer.print(
            &[("name", &node.name)],
            "class $name$(int, metaclass=_enum_type_wrapper.EnumTypeWrapper):\n\
             \x20   __slots__ = ()\n",
        );
        self.printer.indent();
        let type_name = format!("_ClassVar[{}]", self.enum_name(node));
        self.write_values(node, &type_name);
        self.printer.outdent();
    }

    fn write_values_of(&mut self, enums: &[EnumId]) {
        for id in enums {
            let node = &self.pool[*id];
            let type_name = self.enum_name(node);
            self.write_values(node, &type_name);
        }
    }

    fn write_values(&mut self, node: &Enum, type_name: &str) {
        for id in &node.values {
            self.printer.print(
                &[("name", &self.pool[*id].name), ("type", type_name)],
                "$name$: $type$\n",
            );
        }
    }

    fn write_extensions(&mut self, extensions: &[FieldId], number_type: &str) {
        for id in extensions {
            let field = &self.pool[*id];
            self.printer.print(
                &[
                    ("constant", &number_constant(field)),
                    ("type", number_type),
                    ("name", &field.name),
                ],
                "$constant$: $type$\n\
                 $name$: _descriptor.FieldDescriptor\n",
            );
        }
    }

    fn write_message(&mut self, id: MessageId) {
        let message = &self.pool[id];
        let fields = message.fields.iter();
        let fields: Vec<FieldId> = fields
            .copied()
            .filter(|id| !is_keyword(&self.pool[*id].name))
            .collect();
        let extra_base = if has_well_known_base(&message.full_name) {
            format!(", _well_known_types.{}", message.name)
        } else {
            String::new()
        };
        let slots = fields.iter();
        let slots: Vec<String> = slots
            .map(|id| format!("\"{}\"", self.pool[*id].name))
            .collect();
        let mut slots = slots.join(", ");
        if fields.len() == 1 {
            slots.push(',');
        }
        self.printer.print(
            &[
                ("name", &message.name),
                ("extra_base", &extra_base),
                ("slots", &slots),
            ],
            "class $name$(_message.Message$extra_base$):\n\
             \x20   __slots__ = ($slots$)\n",
        );
        self.printer.indent();
        if !message.extension_ranges.is_empty() {
            self.printer
                .print(&[], "Extensions: _python_message._ExtensionDict\n");
        }
        for id in &message.enums {
            self.write_enum(*id);
            self.write_values_of(&[*id]);
        }
        for id in &message.nested {
            self.write_message(*id);
        }
        self.write_extensions(&message.extensions, "_ClassVar[int]");
        for id in &message.fields {
            let constant = number_constant(&self.pool[*id]);
            self.printer
                .print(&[("constant", &constant)], "$constant$: _ClassVar[int]\n");
        }
        for id in &fields {
            let type_name = self.attribute_type(*id, message);
            self.printer.print(
                &[("name", &self.pool[*id].name), ("type", &type_name)],
                "$name$: $type$\n",
            );
        }
        self.write_constructor(id, &fields);
        self.printer.outdent();
    }

    /// Type of the attribute of a message object.
    fn attribute_type(&self, id: FieldId, message: &Message) -> String {
        let field = &self.pool[id];
        if let Some((key, value)) = map_entry(self.pool, id) {
            let container = match value.value_kind() {
                ValueKind::Message => "MessageMap",
                _ => "ScalarMap",
            };
            let key = self.value_type(key, message);
            let value = self.value_type(value, message);
            return format!("_containers.{container}[{key}, {value}]");
        }
        let value = self.value_type(field, message);
        match (field.is_repeated(), field.value_kind()) {
            (false, _) => value,
            (true, ValueKind::Message) => {
                format!("_containers.RepeatedCompositeFieldContainer[{value}]")
            }
            (true, _) => format!("_containers.RepeatedScalarFieldContainer[{value}]"),
        }
    }

    fn write_constructor(&mut self, id: MessageId, fields: &[FieldId]) {
        let message = &self.pool[id];
        // A field called "self" is still allowed as a keyword argument.
        let mut arguments = "self".to_string();
        while self.pool.find_field_by_name(id, &arguments).is_some() {
            arguments.push('_');
        }
        for id in fields {
            let name = &self.pool[*id].name;
            let type_name = self.argument_type(*id, message);
            arguments.push_str(&format!(", {name}: _Optional[{type_name}] = ..."));
        }
        if fields.len() < message.fields.len() {
            arguments.push_str(", **kwargs");
        }
        self.printer.print(
            &[("arguments", &arguments)],
            "def __init__($arguments$) -> None: ...\n",
        );
    }

    /// Type of what a field can be set to in a constructor.
    fn argument_type(&self, id: FieldId, message: &Message) -> String {
        let field = &self.pool[id];
        if let Some((key, value)) = map_entry(self.pool, id) {
            let key = self.value_type(key, message);
            let value = self.value_type(value, message);
            return format!("_Mapping[{key}, {value}]");
        }
        let value = self.value_type(field, message);
        let value = match field.value_kind() {
            ValueKind::Message => {
                let datetime = field
                    .message_type
                    .and_then(|id| datetime_type(&self.pool[id]));
                let datetime = datetime.map(|name| format!("{name}, ")).unwrap_or_default();
                format!("_Union[{datetime}{value}, _Mapping[_Any, _Any]]")
            }
            ValueKind::Enum => format!("_Union[{value}, str]"),
            _ => value,
        };
        if field.is_repeated() {
            format!("_Iterable[{value}]")
        } else {
            value
        }
    }
}

fn default_alias(module: &str) -> String {
    let name = module.rsplit('.').next().unwrap_or(module);
    format!("_{name}")
}
