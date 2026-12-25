//! The part of the module for `descriptor.proto` that creates descriptors
//! without the help of a parser. The pure Python runtime needs this module to
//! read the serialized descriptors of all other files.

use crate::analyzer::pool::{
    DefaultValue, Element, EnumId, Field, FieldId, File, MessageId, Oneof, ValueKind,
};
use crate::generator::number_format::{c_escape, c_hex_escape, simple_dtoa, simple_ftoa};
use crate::generator::{call, sub, Printer, Sub};
use crate::schema::wire::DescriptorMessage;
use crate::schema::{
    DescriptorProto, Edition, EnumDescriptorProto, EnumValueDescriptorProto, FeatureSet,
    FieldDescriptorProto, FieldLabel, FieldType, OneofDescriptorProto, OptionRetention,
    UnknownFieldSet, UnknownValue,
};

use crate::languages::python::module::{options_value, Module, DESCRIPTOR};
use crate::languages::python::names::{module_alias, resolve_keyword};

fn python_bool(value: bool) -> &'static str {
    if value {
        "True"
    } else {
        "False"
    }
}

fn float_literal(value: f64, text: &str) -> String {
    if value.is_nan() {
        "(1e10000 * 0)".to_string()
    } else if value.is_infinite() {
        let sign = if value < 0.0 { "-" } else { "" };
        format!("{sign}1e10000")
    } else {
        format!("float({text})")
    }
}

/// Number of the type that holds the values in the C++ runtime.
fn cpp_type_number(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::Int32 => "1",
        ValueKind::Int64 => "2",
        ValueKind::Uint32 => "3",
        ValueKind::Uint64 => "4",
        ValueKind::Double => "5",
        ValueKind::Float => "6",
        ValueKind::Bool => "7",
        ValueKind::Enum => "8",
        ValueKind::String => "9",
        ValueKind::Message => "10",
    }
}

impl Module<'_> {
    pub(crate) fn is_descriptor_proto(&self) -> bool {
        matches!(
            self.file.name.as_str(),
            "google/protobuf/descriptor.proto" | "net/proto2/proto/descriptor.proto"
        )
    }

    fn default_value(&self, field: &Field) -> String {
        if field.is_repeated() {
            return "[]".to_string();
        }
        match &field.default_value {
            DefaultValue::Int32(value) => value.to_string(),
            DefaultValue::Int64(value) => value.to_string(),
            DefaultValue::Uint32(value) => value.to_string(),
            DefaultValue::Uint64(value) => value.to_string(),
            DefaultValue::Double(value) => float_literal(*value, &simple_dtoa(*value)),
            DefaultValue::Float(value) => float_literal(f64::from(*value), &simple_ftoa(*value)),
            DefaultValue::Bool(value) => python_bool(*value).to_string(),
            DefaultValue::Enum(value) => self.pool[*value].number.to_string(),
            DefaultValue::String(value) => {
                let decode = match field.kind() {
                    FieldType::String => ".decode('utf-8')",
                    _ => "",
                };
                format!("b\"{}\"{decode}", c_escape(value))
            }
            DefaultValue::Unset => "None".to_string(),
        }
    }

    /// Creates the descriptor of the file, up to the `else` for runtimes that
    /// can read serialized descriptors.
    pub(crate) fn write_python_file_descriptor(&self, printer: &mut Printer) {
        let edition = self.file.edition;
        let syntax = match edition {
            Edition::PROTO2 => "proto2",
            Edition::PROTO3 => "proto3",
            _ => "editions",
        };
        let options = options_value(self.proto.options.as_ref());
        printer.print(
            &[
                ("name", &self.file.name),
                ("package", &self.file.package),
                ("syntax", syntax),
                ("edition", &format!("EDITION_{edition}")),
                ("options", &options),
                ("serialized_pb", &c_hex_escape(self.serialized)),
            ],
            "if not _descriptor._USE_C_DESCRIPTORS:\n\
             \x20 DESCRIPTOR = _descriptor.FileDescriptor(\n\
             \x20   name='$name$',\n\
             \x20   package='$package$',\n\
             \x20   syntax='$syntax$',\n\
             \x20   edition='$edition$',\n\
             \x20   serialized_options=$options$,\n\
             \x20   create_key=_descriptor._internal_create_key,\n\
             \x20   serialized_pb=b'$serialized_pb$'\n",
        );
        let all: Vec<&File> = self
            .file
            .dependencies
            .iter()
            .map(|id| &self.pool[*id])
            .collect();
        let public = self.file.public_dependencies.iter();
        let public: Vec<&File> = public.map(|index| all[*index as usize]).collect();
        printer.with_indent(|p| {
            for (list, files) in [("dependencies", all), ("public_dependencies", public)] {
                if files.is_empty() {
                    continue;
                }
                let modules = files.into_iter().map(module_alias);
                let modules: String = modules.map(|name| name + ".DESCRIPTOR,").collect();
                p.with_indent(|p| p.format(",\n$1$=[$2$]", &[list, &modules]));
            }
            p.print(&[], ")\n");
        });
        printer.print(&[], "else:\n");
    }

    /// Creates the descriptors of all types, up to the `else` for runtimes
    /// that can read serialized descriptors.
    pub(crate) fn write_python_descriptors(&self, printer: &mut Printer) -> Result<(), String> {
        let mut messages = self.file.messages.iter();
        let feature_set = messages.find(|id| self.pool[**id].name == "FeatureSet");
        let feature_set = *feature_set.ok_or_else(|| {
            format!(
                "Malformed descriptor.proto doesn't contain {}",
                FeatureSet::FULL_NAME
            )
        })?;
        printer.print(&[], "if not _descriptor._USE_C_DESCRIPTORS:\n");
        printer.with_indent(|p| {
            for (id, proto) in self.file.enums.iter().zip(&self.proto.enum_type) {
                self.write_enum(p, *id, proto);
            }
            for (id, proto) in self.file.messages.iter().zip(&self.proto.message_type) {
                self.write_nested_enums(p, *id, proto);
            }
            for (id, proto) in self.file.messages.iter().zip(&self.proto.message_type) {
                self.write_message(p, *id, proto);
                p.print(&[], "\n");
            }
            self.write_references(p);
            self.write_resolved_features(p, feature_set);
        });
        printer.print(&[], "else:\n");
        Ok(())
    }

    fn write_nested_enums(&self, printer: &mut Printer, id: MessageId, proto: &DescriptorProto) {
        let message = &self.pool[id];
        for (id, proto) in message.nested.iter().zip(&proto.nested_type) {
            self.write_nested_enums(printer, *id, proto);
        }
        for (id, proto) in message.enums.iter().zip(&proto.enum_type) {
            self.write_enum(printer, *id, proto);
        }
    }

    fn write_enum(&self, printer: &mut Printer, id: EnumId, proto: &EnumDescriptorProto) {
        let node = &self.pool[id];
        printer.emit(
            vec![
                sub("descriptor_name", self.enum_name(id)),
                sub("name", &node.name),
                sub("full_name", &node.full_name),
                sub("options", options_value(proto.options.as_ref())),
                call("values", |p| {
                    for (index, value) in proto.value.iter().enumerate() {
                        write_enum_value(p, index, value);
                    }
                }),
            ],
            r#"
              $descriptor_name$ = _descriptor.EnumDescriptor(
                name='$name$',
                full_name='$full_name$',
                filename=None,
                file=DESCRIPTOR,
                create_key=_descriptor._internal_create_key,
                values=[
                  $values$
                ],
                containing_type=None,
                serialized_options=$options$,
              )
              _sym_db.RegisterEnumDescriptor($descriptor_name$)
            "#,
        );
        printer.print(&[], "\n");
    }

    fn write_message(&self, printer: &mut Printer, id: MessageId, proto: &DescriptorProto) {
        let message = &self.pool[id];
        for (id, proto) in message.nested.iter().zip(&proto.nested_type) {
            self.write_message(printer, *id, proto);
        }
        let nested = message.nested.iter();
        let nested: String = nested.map(|id| self.message_name(*id) + ", ").collect();
        let ranges = message.extension_ranges.iter();
        let ranges: String = ranges
            .map(|range| format!("({}, {}), ", range.start, range.end))
            .collect();
        printer.print(&[], "\n");
        printer.emit(
            vec![
                sub("descriptor_name", self.message_name(id)),
                sub("name", &message.name),
                sub("full_name", &message.full_name),
                call("fields", |p| {
                    self.write_fields(p, &message.fields, &proto.field);
                }),
                call("extensions", |p| {
                    self.write_fields(p, &message.extensions, &proto.extension);
                }),
                sub("nested", nested),
                call("enums", |p| {
                    for id in &message.enums {
                        p.print(&[("name", &self.enum_name(*id))], "$name$,\n");
                    }
                }),
                sub("options", options_value(proto.options.as_ref())),
                sub(
                    "is_extendable",
                    python_bool(!message.extension_ranges.is_empty()),
                ),
                sub("ranges", ranges),
                call("oneofs", |p| {
                    for (id, proto) in message.oneofs.iter().zip(&proto.oneof_decl) {
                        write_oneof(p, &self.pool[*id], proto);
                    }
                }),
            ],
            r#"
              $descriptor_name$ = _descriptor.Descriptor(
                name='$name$',
                full_name='$full_name$',
                filename=None,
                file=DESCRIPTOR,
                containing_type=None,
                create_key=_descriptor._internal_create_key,
                fields=[
                  $fields$
                ],
                extensions=[
                  $extensions$
                ],
                nested_types=[$nested$],
                enum_types=[
                  $enums$
                ],
                serialized_options=$options$,
                is_extendable=$is_extendable$,
                extension_ranges=[$ranges$],
                oneofs=[
                  $oneofs$
                ],
              )
            "#,
        );
    }

    fn write_fields(
        &self,
        printer: &mut Printer,
        fields: &[FieldId],
        protos: &[FieldDescriptorProto],
    ) {
        for (id, proto) in fields.iter().zip(protos) {
            self.write_field(printer, &self.pool[*id], proto);
        }
    }

    fn write_field(&self, printer: &mut Printer, field: &Field, proto: &FieldDescriptorProto) {
        let label = if field.is_required() {
            FieldLabel::Required
        } else if field.is_repeated() {
            FieldLabel::Repeated
        } else {
            FieldLabel::Optional
        };
        let json_name = if field.has_json_name {
            format!(", json_name='{}'", field.json_name)
        } else {
            String::new()
        };
        let variables: Vec<Sub> = vec![
            sub("name", &field.name),
            sub("full_name", &field.full_name),
            sub("index", field.index),
            sub("number", field.number),
            sub("type", i32::from(field.kind())),
            sub("cpp_type", cpp_type_number(field.value_kind())),
            sub("label", i32::from(label)),
            sub("has_default_value", python_bool(field.has_default_value)),
            sub("default_value", self.default_value(field)),
            sub("is_extension", python_bool(field.is_extension)),
            sub("options", options_value(proto.options.as_ref())),
            sub("json_name", json_name),
        ];
        printer.emit(
            variables,
            r#"
              _descriptor.FieldDescriptor(
                name='$name$', full_name='$full_name$', index=$index$,
                number=$number$, type=$type$, cpp_type=$cpp_type$, label=$label$,
                has_default_value=$has_default_value$, default_value=$default_value$,
                message_type=None, enum_type=None, containing_type=None,
                is_extension=$is_extension$, extension_scope=None,
                serialized_options=$options$$json_name$, file=DESCRIPTOR,  create_key=_descriptor._internal_create_key),
            "#,
        );
    }

    /// Sets what could not be set before because descriptors refer to each
    /// other in cycles.
    fn write_references(&self, printer: &mut Printer) {
        for id in &self.file.messages {
            self.write_message_references(printer, *id);
        }
        let messages = self.file.messages.iter();
        let messages = messages.map(|id| (&self.pool[*id].name, self.message_name(*id)));
        for (name, descriptor) in messages {
            write_registration(printer, "message_types_by_name", name, &descriptor);
        }
        let enums = self.file.enums.iter();
        for (name, descriptor) in enums.map(|id| (&self.pool[*id].name, self.enum_name(*id))) {
            write_registration(printer, "enum_types_by_name", name, &descriptor);
        }
        for id in &self.file.extensions {
            let name = &self.pool[*id].name;
            write_registration(printer, "extensions_by_name", name, &resolve_keyword(name));
        }
        printer.print(&[], "_sym_db.RegisterFileDescriptor(DESCRIPTOR)\n\n");
    }

    fn write_message_references(&self, printer: &mut Printer, id: MessageId) {
        let message = &self.pool[id];
        for id in &message.nested {
            self.write_message_references(printer, *id);
        }
        let descriptor = self.message_name(id);
        for id in &message.fields {
            let field = &self.pool[*id];
            let types = [
                (
                    "message_type",
                    field.message_type.map(|id| self.message_name(id)),
                ),
                ("enum_type", field.enum_type.map(|id| self.enum_name(id))),
            ];
            for (attribute, type_name) in types {
                let Some(type_name) = type_name else {
                    continue;
                };
                printer.format(
                    "$1$.fields_by_name['$2$'].$3$ = $4$\n",
                    &[&descriptor, &field.name, attribute, &type_name],
                );
            }
        }
        if let Some(parent) = message.containing_type {
            let parent = self.message_name(parent);
            printer.format("$1$.containing_type = $2$\n", &[&descriptor, &parent]);
        }
        for id in &message.enums {
            let name = self.enum_name(*id);
            printer.format("$1$.containing_type = $2$\n", &[&name, &descriptor]);
        }
        for id in &message.oneofs {
            let oneof = &self.pool[*id];
            for id in &oneof.fields {
                printer.format(
                    "$1$.oneofs_by_name['$2$'].fields.append(\n\
                     \x20 $1$.fields_by_name['$3$'])\n\
                     $1$.fields_by_name['$3$'].containing_oneof = $1$.oneofs_by_name['$2$']\n",
                    &[&descriptor, &oneof.name, &self.pool[*id].name],
                );
            }
        }
    }

    /// Sets the features of all descriptors. The runtime cannot resolve them
    /// while it creates the types for features.
    fn write_resolved_features(&self, printer: &mut Printer, feature_set: MessageId) {
        printer.emit(
            vec![sub(
                "features",
                self.resolved_features(feature_set, Element::File(self.id)),
            )],
            r#"
              class _ResolvedFeatures:
                def __init__(self, features = None, **kwargs):
                  if features:
                    for k, v in features.FIELDS.items():
                      setattr(self, k, getattr(features, k))
                  else:
                    for k, v in kwargs.items():
                      setattr(self, k, v)
              DESCRIPTOR._features = $features$
            "#,
        );
        let elements = self.pool.elements(self.id);
        for element in &elements {
            let Element::Message(id) = *element else {
                continue;
            };
            let message = &self.pool[id];
            let name = self.message_name(id);
            self.write_features(printer, feature_set, &name, *element);
            let fields = message.fields.iter().map(|id| Element::Field(*id));
            let oneofs = message.oneofs.iter().map(|id| Element::Oneof(*id));
            let extensions = message.extensions.iter().map(|id| Element::Field(*id));
            for (index, field) in fields.enumerate() {
                let name = format!("{name}.fields[{index}]");
                self.write_features(printer, feature_set, &name, field);
            }
            for (index, oneof) in oneofs.enumerate() {
                let name = format!("{name}.oneofs[{index}]");
                self.write_features(printer, feature_set, &name, oneof);
            }
            for (index, extension) in extensions.enumerate() {
                let name = format!("{name}.extensions[{index}]");
                self.write_features(printer, feature_set, &name, extension);
            }
        }
        for element in &elements {
            let Element::Enum(id) = *element else {
                continue;
            };
            let name = self.enum_name(id);
            self.write_features(printer, feature_set, &name, *element);
            for (index, id) in self.pool[id].values.iter().enumerate() {
                let name = format!("{name}.values[{index}]");
                self.write_features(printer, feature_set, &name, Element::EnumValue(*id));
            }
        }
    }

    fn write_features(
        &self,
        printer: &mut Printer,
        feature_set: MessageId,
        descriptor: &str,
        element: Element,
    ) {
        let features = self.resolved_features(feature_set, element);
        printer.format("$1$._features = $2$\n", &[descriptor, &features]);
    }

    /// An expression for the features of an element, without those for the
    /// source and for other languages.
    fn resolved_features(&self, feature_set: MessageId, element: Element) -> String {
        let bytes = self.pool.features_of(element).to_bytes();
        let features = UnknownFieldSet::from_bytes(&bytes).unwrap_or_default();
        let features = features.fields.iter().filter_map(|feature| {
            let UnknownValue::Varint(number) = feature.value else {
                return None;
            };
            let id = self
                .pool
                .find_field_by_number(feature_set, feature.number as i32)?;
            let field = &self.pool[id];
            let options = field.settings.options.as_ref();
            if options.is_some_and(|o| o.retention == Some(OptionRetention::Source)) {
                return None;
            }
            let enum_type = field.enum_type?;
            let value = self
                .pool
                .find_enum_value_by_number(enum_type, number as i32)?;
            Some(format!(
                "{}={}.values_by_name[\"{}\"].number",
                field.name,
                self.enum_name(enum_type),
                self.pool[value].name
            ))
        });
        let features: Vec<String> = features.collect();
        format!("_ResolvedFeatures({})", features.join(","))
    }
}

fn write_registration(printer: &mut Printer, dictionary: &str, name: &str, descriptor: &str) {
    printer.format(
        "$1$.$2$['$3$'] = $4$\n",
        &[DESCRIPTOR, dictionary, name, descriptor],
    );
}

fn write_enum_value(printer: &mut Printer, index: usize, value: &EnumValueDescriptorProto) {
    printer.emit(
        vec![
            sub("name", value.name.as_deref().unwrap_or_default()),
            sub("index", index),
            sub("number", value.number.unwrap_or_default()),
            sub("options", options_value(value.options.as_ref())),
        ],
        r#"
          _descriptor.EnumValueDescriptor(
            name='$name$', index=$index$, number=$number$,
            serialized_options=$options$,
            type=None,
            create_key=_descriptor._internal_create_key),
        "#,
    );
}

fn write_oneof(printer: &mut Printer, oneof: &Oneof, proto: &OneofDescriptorProto) {
    let options = match options_value(proto.options.as_ref()).as_str() {
        "None" => String::new(),
        value => format!(", serialized_options={value}"),
    };
    printer.emit(
        vec![
            sub("name", &oneof.name),
            sub("full_name", &oneof.full_name),
            sub("index", oneof.index),
            sub("options", options),
        ],
        r#"
          _descriptor.OneofDescriptor(
            name='$name$', full_name='$full_name$',
            index=$index$, containing_type=None,
            create_key=_descriptor._internal_create_key,
          fields=[]$options$),
        "#,
    );
}
