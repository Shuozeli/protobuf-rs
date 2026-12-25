//! Resolves the names in a file to the elements they stand for.

use super::*;
use protoc_rs_parser::tokenizer::is_identifier;
use std::collections::BTreeSet;

const MAX_SUGGESTED_NUMBERS: i32 = 3;

impl FileBuilder<'_, '_> {
    pub(super) fn link_file(&mut self) {
        let proto = self.proto;
        let node = &self.pool()[self.file];
        let (messages, extensions) = (node.messages.clone(), node.extensions.clone());
        let services = node.services.clone();
        for (id, proto) in messages.into_iter().zip(&proto.message_type) {
            self.link_message(id, proto);
        }
        for (id, proto) in extensions.into_iter().zip(&proto.extension) {
            self.link_field(id, proto);
        }
        for (id, proto) in services.into_iter().zip(&proto.service) {
            let methods = self.pool()[id].methods.clone();
            for (id, proto) in methods.into_iter().zip(&proto.method) {
                self.link_method(id, proto);
            }
        }
    }

    fn link_message(&mut self, id: MessageId, proto: &DescriptorProto) {
        let node = &self.pool()[id];
        let (path, nested) = (node.path.clone(), node.nested.clone());
        let (fields, extensions) = (node.fields.clone(), node.extensions.clone());
        for (id, proto) in nested.into_iter().zip(&proto.nested_type) {
            self.link_message(id, proto);
        }
        for (id, proto) in fields.iter().zip(&proto.field) {
            self.link_field(*id, proto);
        }
        for (id, proto) in extensions.into_iter().zip(&proto.extension) {
            self.link_field(id, proto);
        }
        self.link_oneofs(id, &fields, &path);

        let is_map_entry = proto
            .options
            .as_ref()
            .is_some_and(|o| o.map_entry == Some(true));
        if is_map_entry && fields.len() < 2 {
            let message = "Messages with map_entry set must have at least 2 fields.";
            self.error(&path, ErrorLocation::Name, message);
        }
        for id in &fields {
            let field = &self.pool()[*id];
            let oneof = field.containing_oneof;
            if field.proto3_optional && !oneof.is_some_and(|o| self.pool().is_synthetic(o)) {
                let path = field.path.clone();
                let message =
                    "Fields with proto3_optional set must be a member of a one-field oneof";
                self.error(&path, ErrorLocation::Other, message);
            }
        }
        let mut has_synthetic = false;
        for oneof in self.pool()[id].oneofs.clone() {
            if self.pool().is_synthetic(oneof) {
                has_synthetic = true;
            } else if has_synthetic {
                let path = self.pool()[oneof].path.clone();
                let message = "Synthetic oneofs must be after all other oneofs";
                self.error(&path, ErrorLocation::Other, message);
            }
        }
    }

    fn link_oneofs(&mut self, message: MessageId, fields: &[FieldId], path: &[i32]) {
        for (i, id) in fields.iter().enumerate() {
            let Some(oneof) = self.pool()[*id].containing_oneof else {
                continue;
            };
            let has_fields = !self.pool()[oneof].fields.is_empty();
            if has_fields && self.pool()[fields[i - 1]].containing_oneof != Some(oneof) {
                let message = format!(
                    "Fields in the same oneof must be defined consecutively. \"{}\" cannot be \
                     defined before the completion of the \"{}\" oneof definition.",
                    self.pool()[fields[i - 1]].name,
                    self.pool()[oneof].name
                );
                self.error(&child_path(path, 2, i - 1), ErrorLocation::Type, message);
            }
            self.pool_mut()[oneof].fields.push(*id);
        }
        for (i, oneof) in self.pool()[message].oneofs.clone().into_iter().enumerate() {
            if self.pool()[oneof].fields.is_empty() {
                let message = "Oneof must have at least one field.";
                self.error(&child_path(path, 8, i), ErrorLocation::Name, message);
            }
        }
    }

    fn link_field(&mut self, id: FieldId, proto: &FieldDescriptorProto) {
        let path = self.pool()[id].path.clone();
        if !self.link_extendee(id, proto, &path) {
            return;
        }
        let field = &self.pool()[id];
        if field.containing_oneof.is_some() && field.label != FieldLabel::Optional {
            let message = "Fields of oneofs must themselves have label LABEL_OPTIONAL.";
            self.error(&path, ErrorLocation::Name, message);
        }
        if !self.link_field_type(id, proto, &path) {
            return;
        }
        self.register_field_number(id, &path);
    }

    /// Returns false when linking the field must stop.
    fn link_extendee(&mut self, id: FieldId, proto: &FieldDescriptorProto, path: &[i32]) -> bool {
        let Some(extendee) = proto
            .extendee
            .as_ref()
            .filter(|_| self.pool()[id].is_extension)
        else {
            return true;
        };
        let scope = self.pool()[id].full_name.clone();
        let message = match self.lookup_symbol(extendee, &scope, LookupMode::All) {
            None => {
                self.not_defined_error(path, ErrorLocation::Extendee, extendee);
                return false;
            }
            Some(Symbol::Message(message)) => message,
            Some(_) => {
                let text = format!("\"{extendee}\" is not a message type.");
                self.error(path, ErrorLocation::Extendee, text);
                return false;
            }
        };
        if let Some(text) = self.visibility_error(Symbol::Message(message), "target of extend") {
            self.error(path, ErrorLocation::Extendee, text);
            return false;
        }
        self.pool_mut()[id].containing_type = Some(message);
        let number = self.pool()[id].number;
        if !self.pool().is_extension_number(message, number) {
            let text = format!(
                "\"{}\" does not declare {number} as an extension number.",
                self.pool()[message].full_name
            );
            self.error(path, ErrorLocation::Number, text);
        }
        true
    }

    /// Returns false when linking the field must stop.
    fn link_field_type(&mut self, id: FieldId, proto: &FieldDescriptorProto, path: &[i32]) -> bool {
        const TYPE: ErrorLocation = ErrorLocation::Type;
        let declared_kind = self.pool()[id].field_type.map(value_kind);
        let Some(type_name) = &proto.type_name else {
            if matches!(declared_kind, Some(ValueKind::Message | ValueKind::Enum)) {
                let message = "Field with message or enum type missing type_name.";
                self.error(path, TYPE, message);
            }
            return true;
        };
        let scope = self.pool()[id].full_name.clone();
        let Some(symbol) = self.lookup_symbol(type_name, &scope, LookupMode::Types) else {
            self.not_defined_error(path, TYPE, type_name);
            return false;
        };
        if let Some(message) = self.visibility_error(symbol, "") {
            self.error(path, TYPE, message);
            return false;
        }
        if self.pool()[id].field_type.is_none() {
            let field_type = match symbol {
                Symbol::Message(_) => FieldType::Message,
                Symbol::Enum(_) => FieldType::Enum,
                _ => {
                    self.error(path, TYPE, format!("\"{type_name}\" is not a type."));
                    return false;
                }
            };
            self.pool_mut()[id].field_type = Some(field_type);
        }
        match (self.pool()[id].value_kind(), symbol) {
            (ValueKind::Message, Symbol::Message(message)) => {
                self.pool_mut()[id].message_type = Some(message);
                if self.pool()[id].has_default_value {
                    let message = "Messages can't have default values.";
                    self.error(path, ErrorLocation::DefaultValue, message);
                }
            }
            (ValueKind::Message, _) => {
                let message = format!("\"{type_name}\" is not a message type.");
                self.error(path, TYPE, message);
                return false;
            }
            (ValueKind::Enum, Symbol::Enum(enum_type)) => {
                self.pool_mut()[id].enum_type = Some(enum_type);
                self.link_enum_default(id, enum_type, proto, path);
            }
            (ValueKind::Enum, _) => {
                self.error(path, TYPE, format!("\"{type_name}\" is not an enum type."));
                return false;
            }
            _ => self.error(path, TYPE, "Field with primitive type has type_name."),
        }
        true
    }

    fn link_enum_default(
        &mut self,
        id: FieldId,
        enum_type: EnumId,
        proto: &FieldDescriptorProto,
        path: &[i32],
    ) {
        const LOCATION: ErrorLocation = ErrorLocation::DefaultValue;
        let node = &self.pool()[enum_type];
        let value = match &proto.default_value {
            None => node.values.first().copied(),
            Some(name) if !is_identifier(name.as_bytes()) => {
                let message = "Default value for an enum field must be an identifier.";
                self.error(path, LOCATION, message);
                return;
            }
            Some(name) => {
                let mut values = node.values.iter().copied();
                let found = values.find(|value| self.pool()[*value].name == *name);
                if found.is_none() {
                    let message = format!(
                        "Enum type \"{}\" has no value named \"{name}\".",
                        node.full_name
                    );
                    self.error(path, LOCATION, message);
                }
                found
            }
        };
        if let Some(value) = value {
            self.pool_mut()[id].default_value = DefaultValue::Enum(value);
        }
    }

    fn register_field_number(&mut self, id: FieldId, path: &[i32]) {
        let field = &self.pool()[id];
        let Some(parent) = field.containing_type else {
            return;
        };
        let (number, is_extension, file) = (field.number, field.is_extension, self.file);
        let message = &self.pool()[parent];
        let conflict = if number >= 1 && number <= message.sequential_field_limit {
            Some(message.fields[number as usize - 1]).filter(|other| *other != id)
        } else {
            let fields = &mut self.pool_mut()[file].fields_by_number;
            match fields.get(&(parent, number)) {
                Some(other) => Some(*other),
                None => {
                    fields.insert((parent, number), id);
                    None
                }
            }
        };
        let parent_name = self.pool()[parent].full_name.clone();
        if let Some(conflict) = conflict {
            let other = &self.pool()[conflict];
            let message = if is_extension {
                format!(
                    "Extension number {number} has already been used in \"{parent_name}\" by \
                     extension \"{}\".",
                    other.full_name
                )
            } else {
                format!(
                    "Field number {number} has already been used in \"{parent_name}\" by field \
                     \"{}\". {}.",
                    other.name,
                    self.next_free_number(parent)
                )
            };
            self.error(path, ErrorLocation::Number, message);
        } else if is_extension && !self.pool_mut().add_extension(parent, id) {
            let pool = self.pool();
            let Some(other) = pool.find_extension_by_number(parent, number) else {
                return;
            };
            let message = format!(
                "Extension number {number} has already been used in \"{parent_name}\" by \
                 extension \"{}\" defined in {}.",
                pool[other].full_name, pool[pool[other].file].name
            );
            self.warning(path, ErrorLocation::Number, message);
        }
    }

    fn next_free_number(&self, message: MessageId) -> String {
        let pool = self.pool();
        let node = &pool[message];
        let mut used = BTreeSet::new();
        used.extend(node.fields.iter().map(|id| {
            let number = i64::from(pool[*id].number);
            (number, number)
        }));
        let extensions = node.extension_ranges.iter().map(|r| (r.start, r.end));
        let ranges = extensions.chain(node.reserved_ranges.iter().copied());
        used.extend(ranges.map(|(start, end)| (i64::from(start), i64::from(end) - 1)));
        let mut next = 1;
        for (start, end) in used {
            if start <= next && next <= end {
                next = end + 1;
            } else {
                break;
            }
        }
        if next <= i64::from(MAX_FIELD_NUMBER) {
            format!("Next available field number is {next}")
        } else {
            "There are no available field numbers".to_string()
        }
    }

    fn link_method(&mut self, id: MethodId, proto: &MethodDescriptorProto) {
        let input = self.link_method_type(id, &proto.input_type, ErrorLocation::InputType);
        self.pool_mut()[id].input_type = input;
        let output = self.link_method_type(id, &proto.output_type, ErrorLocation::OutputType);
        self.pool_mut()[id].output_type = output;
    }

    fn link_method_type(
        &mut self,
        id: MethodId,
        name: &Option<String>,
        location: ErrorLocation,
    ) -> Option<MessageId> {
        let name = name.as_deref().unwrap_or_default();
        let method = &self.pool()[id];
        let (scope, path) = (method.full_name.clone(), method.path.clone());
        match self.lookup_symbol(name, &scope, LookupMode::All) {
            None => self.not_defined_error(&path, location, name),
            Some(Symbol::Message(message)) => {
                match self.visibility_error(Symbol::Message(message), "") {
                    Some(text) => self.error(&path, location, text),
                    None => return Some(message),
                }
            }
            Some(_) => {
                let text = format!("\"{name}\" is not a message type.");
                self.error(&path, location, text);
            }
        }
        None
    }

    /// `None` when the symbol may be used in this file.
    fn visibility_error(&self, symbol: Symbol, usage: &str) -> Option<String> {
        if !self.owner.config.enforce_visibility {
            return None;
        }
        let pool = self.pool();
        let (name, features, visibility, is_nested) = match symbol {
            Symbol::Message(id) => {
                let node = &pool[id];
                let is_nested = node.containing_type.is_some();
                (
                    &node.full_name,
                    &node.settings.features,
                    node.visibility,
                    is_nested,
                )
            }
            Symbol::Enum(id) => {
                let node = &pool[id];
                let is_nested = node.containing_type.is_some();
                (
                    &node.full_name,
                    &node.settings.features,
                    node.visibility,
                    is_nested,
                )
            }
            _ => return None,
        };
        let file = pool.file_of(symbol);
        let default = features.default_symbol_visibility;
        let is_exported = match (visibility, default) {
            (Visibility::Export, _) => true,
            (Visibility::Local, _) => false,
            (Visibility::Unset, Some(DefaultSymbolVisibility::ExportTopLevel)) => !is_nested,
            (
                Visibility::Unset,
                Some(DefaultSymbolVisibility::LocalAll | DefaultSymbolVisibility::Strict),
            ) => false,
            (Visibility::Unset, _) => true,
        };
        if file == self.file || is_exported {
            return None;
        }
        let reason = if visibility == Visibility::Local {
            "It is explicitly marked 'local'".to_string()
        } else {
            format!(
                "It defaulted to local from file-level 'option \
                 features.default_symbol_visibility = '{}';",
                default.map_or("DEFAULT_SYMBOL_VISIBILITY_UNKNOWN", |v| v.value_name())
            )
        };
        Some(format!(
            "Symbol \"{name}\", defined in \"{}\" {usage} is not visible from \"{}\". {reason} \
             and cannot be accessed outside its own file",
            pool[file].name, self.file_name
        ))
    }

    /// Suggests free numbers for top-level messages with invalid ones.
    pub(super) fn suggest_field_numbers(&mut self) {
        for id in self.pool()[self.file].messages.clone() {
            let Some(hint) = self.number_hints.remove(&Some(id)) else {
                continue;
            };
            let count = hint.count.min(MAX_SUGGESTED_NUMBERS);
            let Some(reason) = hint.first_reason.filter(|_| count > 0) else {
                continue;
            };
            let numbers: Vec<String> = self
                .free_numbers(id, count as usize)
                .iter()
                .map(i32::to_string)
                .collect();
            let message = format!(
                "Suggested field numbers for {}: {}",
                self.pool()[id].full_name,
                numbers.join(", ")
            );
            let subject = self.pool()[id].full_name.clone();
            self.error_about(&subject, &reason, ErrorLocation::Number, message);
        }
    }

    fn free_numbers(&self, message: MessageId, count: usize) -> Vec<i32> {
        let pool = self.pool();
        let node = &pool[message];
        let mut used: Vec<(i32, i32)> = Vec::new();
        for id in node.fields.iter().chain(&node.extensions) {
            let number = pool[*id].number;
            if (1..=MAX_FIELD_NUMBER).contains(&number) {
                used.push((number, number + 1));
            }
        }
        let extensions = node.extension_ranges.iter().map(|r| (r.start, r.end));
        for (from, to) in node.reserved_ranges.iter().copied().chain(extensions) {
            let clamp = |n: i32| n.clamp(0, MAX_FIELD_NUMBER + 1);
            if clamp(from) < clamp(to) {
                used.push((clamp(from), clamp(to)));
            }
        }
        used.push((MAX_FIELD_NUMBER, MAX_FIELD_NUMBER + 1));
        used.push((FIRST_RESERVED_NUMBER, LAST_RESERVED_NUMBER));
        used.sort_unstable();
        let mut free = Vec::new();
        let mut next = 1;
        for (from, to) in used {
            while next < from && free.len() < count {
                free.push(next);
                next += 1;
            }
            if free.len() == count {
                break;
            }
            next = next.max(to);
        }
        free
    }
}
