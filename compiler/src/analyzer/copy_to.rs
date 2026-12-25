//! Turns linked descriptors back into `FileDescriptorProto`, with all names
//! resolved.

use crate::parser::number_format::{c_escape, simple_dtoa, simple_ftoa};
use crate::schema::*;

use crate::analyzer::builder::ElementOptions;
use crate::analyzer::pool::*;

/// Options as they appear in descriptors, with the features put back.
pub(crate) fn options_of<O: ElementOptions>(settings: &Settings<O>) -> Option<O> {
    let mut options = settings.options.clone();
    if let Some(features) = &settings.own_features {
        *options.get_or_insert_with(O::default).features_mut() = Some(features.clone());
    }
    options
}

impl DescriptorPool {
    /// The file as `protoc` writes it to a descriptor set, without
    /// `source_code_info` and JSON names.
    pub fn file_proto(&self, id: FileId) -> FileDescriptorProto {
        let file = &self[id];
        let (syntax, edition) = match file.edition {
            Edition::PROTO2 => (None, None),
            Edition::PROTO3 => (Some("proto3"), None),
            edition => (Some("editions"), Some(edition)),
        };
        let dependencies = file.dependencies.iter();
        FileDescriptorProto {
            name: Some(file.name.clone()),
            package: Some(file.package.clone()).filter(|package| !package.is_empty()),
            dependency: dependencies.map(|id| self[*id].name.clone()).collect(),
            message_type: file
                .messages
                .iter()
                .map(|id| self.message_proto(*id))
                .collect(),
            enum_type: file.enums.iter().map(|id| self.enum_proto(*id)).collect(),
            service: file
                .services
                .iter()
                .map(|id| self.service_proto(*id))
                .collect(),
            extension: file
                .extensions
                .iter()
                .map(|id| self.field_proto(*id))
                .collect(),
            options: options_of(&file.settings),
            public_dependency: file.public_dependencies.clone(),
            weak_dependency: file.weak_dependencies.clone(),
            syntax: syntax.map(str::to_string),
            edition,
            option_dependency: file.option_dependencies.clone(),
            ..Default::default()
        }
    }

    /// Fills in the JSON name of every field, which descriptors otherwise only
    /// have when the source sets it.
    pub fn add_json_names(&self, id: FileId, proto: &mut FileDescriptorProto) {
        let file = &self[id];
        self.add_field_json_names(&file.extensions, &mut proto.extension);
        for (id, proto) in file.messages.iter().zip(&mut proto.message_type) {
            self.add_message_json_names(*id, proto);
        }
    }

    fn add_message_json_names(&self, id: MessageId, proto: &mut DescriptorProto) {
        let message = &self[id];
        self.add_field_json_names(&message.fields, &mut proto.field);
        self.add_field_json_names(&message.extensions, &mut proto.extension);
        for (id, proto) in message.nested.iter().zip(&mut proto.nested_type) {
            self.add_message_json_names(*id, proto);
        }
    }

    fn add_field_json_names(&self, fields: &[FieldId], protos: &mut [FieldDescriptorProto]) {
        for (id, proto) in fields.iter().zip(protos) {
            proto.json_name = Some(self[*id].json_name.clone());
        }
    }

    fn message_proto(&self, id: MessageId) -> DescriptorProto {
        let message = &self[id];
        let extension_range = message.extension_ranges.iter().map(|range| ExtensionRange {
            start: Some(range.start),
            end: Some(range.end),
            options: options_of(&range.settings),
            ..Default::default()
        });
        let reserved_range = message
            .reserved_ranges
            .iter()
            .map(|(start, end)| ReservedRange {
                start: Some(*start),
                end: Some(*end),
                ..Default::default()
            });
        let oneof_decl = message.oneofs.iter().map(|id| OneofDescriptorProto {
            name: Some(self[*id].name.clone()),
            options: options_of(&self[*id].settings),
            ..Default::default()
        });
        DescriptorProto {
            name: Some(message.name.clone()),
            field: message
                .fields
                .iter()
                .map(|id| self.field_proto(*id))
                .collect(),
            nested_type: message
                .nested
                .iter()
                .map(|id| self.message_proto(*id))
                .collect(),
            enum_type: message
                .enums
                .iter()
                .map(|id| self.enum_proto(*id))
                .collect(),
            extension_range: extension_range.collect(),
            extension: message
                .extensions
                .iter()
                .map(|id| self.field_proto(*id))
                .collect(),
            options: options_of(&message.settings),
            oneof_decl: oneof_decl.collect(),
            reserved_range: reserved_range.collect(),
            reserved_name: message.reserved_names.clone(),
            visibility: Some(message.visibility).filter(|v| *v != Visibility::Unset),
            ..Default::default()
        }
    }

    fn field_proto(&self, id: FieldId) -> FieldDescriptorProto {
        let field = &self[id];
        let is_legacy = self[field.file].edition.is_legacy();
        // Files with an edition have no keywords for these, only features.
        let label = match field.label {
            FieldLabel::Required if !is_legacy => FieldLabel::Optional,
            label => label,
        };
        let field_type = match field.kind() {
            FieldType::Group if !is_legacy => FieldType::Message,
            field_type => field_type,
        };
        let message_name = field.message_type.map(|id| &self[id].full_name);
        let type_name = message_name.or(field.enum_type.map(|id| &self[id].full_name));
        let extendee = field.containing_type.filter(|_| field.is_extension);
        let mut options = options_of(&field.settings);
        if let Some(ctype) = field.legacy_ctype {
            options.get_or_insert_with(FieldOptions::default).ctype = Some(ctype);
        }
        FieldDescriptorProto {
            name: Some(field.name.clone()),
            extendee: extendee.map(|id| format!(".{}", self[id].full_name)),
            number: Some(field.number),
            label: Some(label),
            r#type: Some(field_type),
            type_name: type_name.map(|name| format!(".{name}")),
            default_value: field
                .has_default_value
                .then(|| self.default_value_text(field)),
            options,
            oneof_index: field.containing_oneof.map(|id| self[id].index as i32),
            json_name: field.has_json_name.then(|| field.json_name.clone()),
            proto3_optional: field.proto3_optional.then_some(true),
            ..Default::default()
        }
    }

    fn default_value_text(&self, field: &Field) -> String {
        match &field.default_value {
            DefaultValue::Int32(v) => v.to_string(),
            DefaultValue::Int64(v) => v.to_string(),
            DefaultValue::Uint32(v) => v.to_string(),
            DefaultValue::Uint64(v) => v.to_string(),
            DefaultValue::Double(v) => simple_dtoa(*v),
            DefaultValue::Float(v) => simple_ftoa(*v),
            DefaultValue::Bool(v) => v.to_string(),
            DefaultValue::Enum(id) => self[*id].name.clone(),
            DefaultValue::String(bytes) if field.kind() == FieldType::Bytes => c_escape(bytes),
            DefaultValue::String(bytes) => String::from_utf8_lossy(bytes).into_owned(),
            DefaultValue::Unset => String::new(),
        }
    }

    fn enum_proto(&self, id: EnumId) -> EnumDescriptorProto {
        let node = &self[id];
        let value = node.values.iter().map(|id| EnumValueDescriptorProto {
            name: Some(self[*id].name.clone()),
            number: Some(self[*id].number),
            options: options_of(&self[*id].settings),
            ..Default::default()
        });
        let reserved_range = node
            .reserved_ranges
            .iter()
            .map(|(start, end)| EnumReservedRange {
                start: Some(*start),
                end: Some(*end),
                ..Default::default()
            });
        EnumDescriptorProto {
            name: Some(node.name.clone()),
            value: value.collect(),
            options: options_of(&node.settings),
            reserved_range: reserved_range.collect(),
            reserved_name: node.reserved_names.clone(),
            visibility: Some(node.visibility).filter(|v| *v != Visibility::Unset),
            ..Default::default()
        }
    }

    fn service_proto(&self, id: ServiceId) -> ServiceDescriptorProto {
        let service = &self[id];
        ServiceDescriptorProto {
            name: Some(service.name.clone()),
            method: service
                .methods
                .iter()
                .map(|id| self.method_proto(*id))
                .collect(),
            options: options_of(&service.settings),
            ..Default::default()
        }
    }

    fn method_proto(&self, id: MethodId) -> MethodDescriptorProto {
        let method = &self[id];
        let name = |id: Option<MessageId>| id.map(|id| format!(".{}", self[id].full_name));
        MethodDescriptorProto {
            name: Some(method.name.clone()),
            input_type: name(method.input_type),
            output_type: name(method.output_type),
            options: options_of(&method.settings),
            client_streaming: method.client_streaming.then_some(true),
            server_streaming: method.server_streaming.then_some(true),
            ..Default::default()
        }
    }
}
