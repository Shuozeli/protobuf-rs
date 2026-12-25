//! Rules that need complete options and features.

use super::*;
use crate::analyzer::names::PrefixRemover;

const DESCRIPTOR_FILE: &str = "google/protobuf/descriptor.proto";

/// Messages that anyone may extend, to define custom options.
const OPTIONS_TYPES: [&str; 9] = [
    "FileOptions",
    "MessageOptions",
    "FieldOptions",
    "EnumOptions",
    "EnumValueOptions",
    "ServiceOptions",
    "MethodOptions",
    "OneofOptions",
    "ExtensionRangeOptions",
];

const STYLE_OPT_OUT: &str =
    " (features.enforce_naming_style = STYLE_LEGACY can be used to opt out of this check)";
const COLLISION_OPT_OUT: &str =
    " (features.enforce_naming_style = STYLE2024 can be used to opt out of this check)";
const LIMITS_OPT_OUT: &str = " (features.enforce_proto_limits = LEGACY_NO_EXPLICIT_LIMITS can be \
                              used to opt out of this check)";

const LIMIT_FIELDS_PER_MESSAGE: usize = 1500;
const LIMIT_ONEOFS_PER_MESSAGE: usize = 1000;
const LIMIT_FIELDS_PER_ONEOF: usize = 1200;
const LIMIT_VALUES_PER_ENUM: usize = 1700;

fn is_options_type(name: &str, packages: &[&str]) -> bool {
    let split = name.rsplit_once('.');
    split
        .is_some_and(|(package, name)| packages.contains(&package) && OPTIONS_TYPES.contains(&name))
}

fn is_scalar_type_name(name: &str) -> bool {
    name == "enum" || FieldType::from_proto_name(name).is_some()
}

impl FileBuilder<'_, '_> {
    pub(super) fn validate_element(&mut self, element: Element) {
        match element {
            Element::File(_) => self.validate_file(),
            Element::Message(id) => {
                self.check_json_names(id);
                self.validate_extension_ranges(id);
            }
            Element::Field(id) => self.validate_field(id),
            Element::Enum(id) => self.validate_enum(id),
            Element::EnumValue(id) => self.validate_enum_value(id),
            Element::Service(id) => self.validate_service(id),
            Element::Oneof(_) | Element::ExtensionRange(..) | Element::Method(_) => {}
        }
    }

    fn is_lite(&self, file: FileId) -> bool {
        let options = self.pool()[file].settings.options.as_ref();
        options.is_some_and(|o| o.optimize_for == Some(OptimizeMode::LiteRuntime))
    }

    fn validate_file(&mut self) {
        let file = self.file;
        if !self.edition.is_legacy() {
            let settings = &self.pool()[file].settings;
            let is_required =
                settings.features.field_presence == Some(FieldPresence::LegacyRequired);
            let options = settings.options.as_ref();
            let checks_utf8 = options.is_some_and(|o| o.java_string_check_utf8 == Some(true));
            if is_required {
                let message = "Required presence can't be specified by default.";
                self.error(&[], ErrorLocation::Editions, message);
            }
            if checks_utf8 {
                let message = "File option java_string_check_utf8 is not allowed under editions. \
                               Use the (pb.java).utf8_validation feature to control this \
                               behavior.";
                self.error(&[], ErrorLocation::Editions, message);
            }
        }
        if !self.is_lite(file) {
            let mut imports = self.pool()[file].dependencies.iter().copied();
            if let Some(import) = imports.find(|import| self.is_lite(*import)) {
                let name = self.pool()[import].name.clone();
                let message = format!(
                    "Files that do not use optimize_for = LITE_RUNTIME cannot import files which \
                     do use this option.  This file is not lite, but it imports \"{name}\" which \
                     is."
                );
                self.import_error(&name, message);
            }
        }
        if self.edition == Edition::PROTO3 {
            for id in self.pool()[file].extensions.clone() {
                self.validate_proto3_field(id);
            }
            for id in self.pool()[file].messages.clone() {
                self.validate_proto3_message(id);
            }
        }
        if self.edition < Edition::V2024 && !self.pool()[file].option_dependencies.is_empty() {
            let message = "option imports are not supported before edition 2024.";
            self.import_error("option", message.to_string());
        }
        if self.edition >= Edition::V2024 && !self.pool()[file].weak_dependencies.is_empty() {
            let message = "weak imports are not allowed under edition 2024 and beyond.";
            self.import_error("weak", message.to_string());
        }
    }

    fn validate_proto3_message(&mut self, id: MessageId) {
        let node = self.pool()[id].clone();
        for nested in node.nested {
            self.validate_proto3_message(nested);
        }
        for field in node.fields.into_iter().chain(node.extensions) {
            self.validate_proto3_field(field);
        }
        if !node.extension_ranges.is_empty() {
            let message = "Extension ranges are not allowed in proto3.";
            self.error(
                &child_path(&node.path, 5, 0),
                ErrorLocation::Number,
                message,
            );
        }
        if self.pool().is_message_set(id) {
            let message = "MessageSet is not supported in proto3.";
            self.error(&node.path, ErrorLocation::Name, message);
        }
    }

    fn validate_proto3_field(&mut self, id: FieldId) {
        let pool = self.pool();
        let field = &pool[id];
        let parent_name = field.containing_type.map(|m| pool[m].full_name.clone());
        let parent_name = parent_name.unwrap_or_default();
        let is_option = is_options_type(&parent_name, &["google.protobuf", "proto2"]);
        let closed_enum = field.enum_type.map(|e| &pool[e]).filter(|e| e.is_closed());
        let mut problems = Vec::new();
        if field.is_extension && !is_option {
            let message = "Extensions in proto3 are only allowed for defining options.";
            problems.push((ErrorLocation::Extendee, message.to_string()));
        }
        if field.is_required() {
            let message = "Required fields are not allowed in proto3.";
            problems.push((ErrorLocation::Type, message.to_string()));
        }
        if field.has_default_value {
            let message = "Explicit default values are not allowed in proto3.";
            problems.push((ErrorLocation::DefaultValue, message.to_string()));
        }
        if let Some(enum_type) = closed_enum {
            let message = format!(
                "Enum type \"{}\" is not an open enum, but is used in \"{parent_name}\" which is \
                 a proto3 message type.",
                enum_type.full_name
            );
            problems.push((ErrorLocation::Type, message));
        }
        if field.kind() == FieldType::Group {
            let message = "Groups are not supported in proto3 syntax.";
            problems.push((ErrorLocation::Type, message.to_string()));
        }
        let path = field.path.clone();
        for (location, message) in problems {
            self.error(&path, location, message);
        }
    }

    // Messages.

    fn check_json_names(&mut self, id: MessageId) {
        let options = self.pool()[id].settings.options.as_ref();
        if options.is_some_and(|o| o.deprecated_legacy_json_field_conflicts == Some(true)) {
            return;
        }
        self.check_json_name_conflicts(id, false);
        self.check_json_name_conflicts(id, true);
    }

    fn check_json_name_conflicts(&mut self, id: MessageId, use_custom_names: bool) {
        struct Known {
            field: String,
            is_custom: bool,
        }
        let node = &self.pool()[id];
        let is_lenient = node.settings.features.json_format == Some(JsonFormat::LegacyBestEffort);
        let message_name = node.full_name.clone();
        let mut names: HashMap<String, Known> = HashMap::new();
        for field in node.fields.clone() {
            let field = &self.pool()[field];
            let (name, path) = (field.name.clone(), field.path.clone());
            let default_name = names::to_json_name(&name);
            let is_custom =
                use_custom_names && field.has_json_name && field.json_name != default_name;
            let json_name = if is_custom {
                field.json_name.clone()
            } else {
                default_name
            };
            if is_custom && json_name.starts_with('[') && json_name.ends_with(']') {
                let message = format!(
                    "The custom JSON name of field \"{name}\" (\"{json_name}\") is invalid: JSON \
                     names may not start with '[' and end with ']'."
                );
                self.error(&path, ErrorLocation::Name, message);
                continue;
            }
            let Some(known) = names.get(&json_name) else {
                let known = Known {
                    field: name,
                    is_custom,
                };
                names.insert(json_name, known);
                continue;
            };
            if use_custom_names && !is_custom && !known.is_custom {
                continue;
            }
            let kind = |is_custom| if is_custom { "custom" } else { "default" };
            let message = format!(
                "The {} JSON name of field \"{name}\" (\"{json_name}\") conflicts with the {} \
                 JSON name of field \"{}\".",
                kind(is_custom),
                kind(known.is_custom),
                known.field
            );
            let severity = if is_lenient && !(is_custom && known.is_custom) {
                Severity::Warning
            } else {
                Severity::Error
            };
            let place = Place::Element(path, ErrorLocation::Name);
            self.report(severity, place, Some(&message_name), message);
        }
    }

    fn validate_extension_ranges(&mut self, id: MessageId) {
        let node = &self.pool()[id];
        let (path, ranges) = (node.path.clone(), node.extension_ranges.clone());
        let max = if self.pool().is_message_set(id) {
            i32::MAX
        } else {
            MAX_FIELD_NUMBER
        };
        let mut names = HashSet::new();
        for (i, range) in ranges.iter().enumerate() {
            if i64::from(range.end) > i64::from(max) + 1 {
                let message = format!("Extension numbers cannot be greater than {max}.");
                self.error(&path, ErrorLocation::Number, message);
            }
            let Some(options) = &range.settings.options else {
                continue;
            };
            if options.declaration.is_empty() {
                continue;
            }
            let range_path = child_path(&path, 5, i);
            if options.verification == Some(VerificationState::Unverified) {
                let message = "Cannot mark the extension range as UNVERIFIED when it has \
                               extension(s) declared.";
                self.error(&range_path, ErrorLocation::Extendee, message);
                return;
            }
            self.validate_declarations(&options.declaration, range, &range_path, &mut names);
        }
    }

    fn validate_declarations(
        &mut self,
        declarations: &[ExtensionDeclaration],
        range: &ExtensionRangeNode,
        path: &[i32],
        names: &mut HashSet<String>,
    ) {
        let mut numbers = HashSet::new();
        for declaration in declarations {
            let number = declaration.number.unwrap_or(0);
            if number < range.start || number >= range.end {
                let message =
                    format!("Extension declaration number {number} is not in the extension range.");
                self.error(path, ErrorLocation::Number, message);
            }
            if !numbers.insert(number) {
                let message =
                    format!("Extension declaration number {number} is declared multiple times.");
                self.error(path, ErrorLocation::Number, message);
            }
            let (name, type_name) = match (&declaration.full_name, &declaration.r#type) {
                (Some(name), Some(type_name)) => (name, type_name),
                (None, None) if declaration.reserved == Some(true) => continue,
                _ => {
                    let message = format!(
                        "Extension declaration #{number} should have both \"full_name\" and \
                         \"type\" set."
                    );
                    self.error(path, ErrorLocation::Extendee, message);
                    continue;
                }
            };
            if !names.insert(name.clone()) {
                let message =
                    format!("Extension field name \"{name}\" is declared multiple times.");
                self.error_about(name, path, ErrorLocation::Name, message);
                return;
            }
            self.validate_declared_symbol(name, path);
            if !is_scalar_type_name(type_name) {
                self.validate_declared_symbol(type_name, path);
            }
        }
    }

    fn validate_declared_symbol(&mut self, symbol: &str, path: &[i32]) {
        let message = if !symbol.starts_with('.') {
            format!("\"{symbol}\" must have a leading dot to indicate the fully-qualified scope.")
        } else if !names::is_valid_qualified_name(symbol) {
            format!("\"{symbol}\" contains invalid identifiers.")
        } else {
            return;
        };
        self.error(path, ErrorLocation::Name, message);
    }

    // Fields.

    fn validate_field(&mut self, id: FieldId) {
        let field = self.pool()[id].clone();
        let path = &field.path;
        let options = field.settings.options.clone().unwrap_or_default();
        if self.owner.config.check_feature_support {
            if let Err(message) = features::validate_field_support(self.pool(), id) {
                self.error(path, ErrorLocation::OptionName, message);
            }
        }
        if !self.edition.is_legacy() {
            for message in self.field_feature_problems(id, &field, &options) {
                self.error(path, ErrorLocation::Name, message);
            }
        }
        for (location, message) in self.field_option_problems(&field, &options) {
            self.error(path, location, message);
        }
        if self.pool().is_map(id) {
            self.validate_map_field(id, &field);
        }
        self.validate_jstype(&field, options.jstype);
        if field.is_extension
            && field.has_json_name
            && field.json_name != names::to_json_name(&field.name)
        {
            let message = "option json_name is not allowed on extension fields.";
            self.error(path, ErrorLocation::OptionName, message);
        }
        if field.json_name.contains('\0') {
            let message = "json_name cannot have embedded null characters.";
            self.error(path, ErrorLocation::OptionName, message);
        }
        if field.is_extension {
            self.check_extension_declaration(&field);
        }
    }

    fn field_option_problems(
        &self,
        field: &Field,
        options: &FieldOptions,
    ) -> Vec<(ErrorLocation, &'static str)> {
        let mut problems = Vec::new();
        if self.edition >= Edition::V2024 && field.legacy_ctype.is_some() {
            problems.push((
                ErrorLocation::Type,
                "ctype option is not allowed under edition 2024 and beyond. Use the feature \
                 string_type = VIEW|CORD|STRING|... instead.",
            ));
        }
        let is_unverified_lazy = options.unverified_lazy == Some(true);
        if options.lazy == Some(true) || is_unverified_lazy {
            if field.kind() != FieldType::Message {
                problems.push((
                    ErrorLocation::Type,
                    "[lazy = true] can only be specified for submessage fields.",
                ));
            }
            if is_unverified_lazy && field.is_extension {
                problems.push((
                    ErrorLocation::Type,
                    "Extensions cannot be marked as unverified_lazy.",
                ));
            }
        }
        if options.packed == Some(true) && !field.is_packable() {
            problems.push((
                ErrorLocation::Type,
                "[packed = true] can only be specified for repeated primitive fields.",
            ));
        }
        let pool = self.pool();
        if field
            .containing_type
            .is_some_and(|m| pool.is_message_set(m))
        {
            if !field.is_extension {
                problems.push((
                    ErrorLocation::Name,
                    "MessageSets cannot have fields, only extensions.",
                ));
            } else if field.is_required()
                || field.is_repeated()
                || field.kind() != FieldType::Message
            {
                problems.push((
                    ErrorLocation::Type,
                    "Extensions of MessageSets must be optional messages.",
                ));
            }
        }
        let is_foreign = field
            .containing_type
            .is_some_and(|m| !self.is_lite(pool[m].file));
        if self.is_lite(field.file) && is_foreign {
            problems.push((
                ErrorLocation::Extendee,
                "Extensions to non-lite types can only be declared in non-lite files.  Note that \
                 you cannot extend a non-lite type to contain a lite type, but the reverse is \
                 allowed.",
            ));
        }
        let has_map_entry_type = field.message_type.is_some_and(|m| pool.is_map_entry(m));
        if field.kind() == FieldType::Group && has_map_entry_type {
            problems.push((
                ErrorLocation::Type,
                "Groups cannot be map entries. Use a regular message field with map<KeyType, \
                 ValueType> syntax instead.",
            ));
        }
        problems
    }

    fn field_feature_problems(
        &self,
        id: FieldId,
        field: &Field,
        options: &FieldOptions,
    ) -> Vec<&'static str> {
        let pool = self.pool();
        let mut problems = Vec::new();
        if field.declared_label == Some(FieldLabel::Required) {
            problems.push(
                "Required label is not allowed under editions.  Use the feature field_presence = \
                 LEGACY_REQUIRED to control this behavior.",
            );
        }
        if field.declared_type == Some(FieldType::Group) {
            problems.push(
                "Group types are not allowed under editions.  Use the feature message_encoding = \
                 DELIMITED to control this behavior.",
            );
        }
        if options.packed.is_some() {
            problems.push(
                "Field option packed is not allowed under editions.  Use the \
                 repeated_field_encoding feature to control this behavior.",
            );
        }
        if !field.is_repeated() && !field.has_presence() {
            if field.has_default_value {
                problems.push("Implicit presence fields can't specify defaults.");
            }
            if field.enum_type.is_some_and(|e| pool[e].is_closed()) {
                problems.push("Implicit presence enum fields must always be open.");
            }
        }
        if field.is_extension && field.is_required() {
            problems.push("Extensions can't be required.");
        }
        if field.containing_type.is_some_and(|m| pool.is_map_entry(m)) {
            return problems;
        }
        let own = field.settings.own_features.clone().unwrap_or_default();
        if let Some(presence) = own.field_presence {
            if field.containing_oneof.is_some() {
                problems.push("Oneof fields can't specify field presence.");
            } else if field.is_repeated() {
                problems.push("Repeated fields can't specify field presence.");
            } else if field.is_extension && presence != FieldPresence::LegacyRequired {
                problems.push("Extensions can't specify field presence.");
            } else if field.message_type.is_some() && presence == FieldPresence::Implicit {
                problems.push("Message fields can't specify implicit presence.");
            }
        }
        if !field.is_repeated() && own.repeated_field_encoding.is_some() {
            problems.push("Only repeated fields can specify repeated field encoding.");
        }
        let is_map = pool.is_map(id);
        let map_fields = field
            .message_type
            .filter(|_| is_map)
            .map(|m| &pool[m].fields);
        let has_string = field.kind() == FieldType::String
            || (map_fields.into_iter().flatten()).any(|f| pool[*f].kind() == FieldType::String);
        if !has_string && own.utf8_validation.is_some() {
            problems.push("Only string fields can specify utf8 validation.");
        }
        if !field.is_packable()
            && own.repeated_field_encoding == Some(RepeatedFieldEncoding::Packed)
        {
            problems
                .push("Only repeated primitive fields can specify PACKED repeated field encoding.");
        }
        let is_message = field.value_kind() == ValueKind::Message
            && !field.message_type.is_some_and(|m| pool.is_map_entry(m));
        if !is_message && own.message_encoding.is_some() {
            problems.push("Only message fields can specify message encoding.");
        }
        problems
    }

    fn validate_map_field(&mut self, id: FieldId, field: &Field) {
        let Some(entry) = field.message_type else {
            return;
        };
        let node = self.pool()[entry].clone();
        let entry_name = format!("{}Entry", names::to_camel_case(&field.name, false));
        if !field.is_repeated()
            || node.name != entry_name
            || field.containing_type != node.containing_type
        {
            let mut message = format!(
                "{} is a synthetic MapEntry message type, which is not allowed to be used as a \
                 field type.",
                node.full_name
            );
            if let Some(container) = node.containing_type {
                let scope = self.pool()[container].full_name.clone();
                let other = match self.lookup_symbol(&node.name, &scope, LookupMode::Types) {
                    Some(Symbol::Message(m)) if m != entry => Some(&self.pool()[m].full_name),
                    Some(Symbol::Enum(e)) => Some(&self.pool()[e].full_name),
                    _ => None,
                };
                if let Some(other) = other {
                    message.push_str(&format!(" Maybe you meant \".{other}\"?"));
                }
            }
            self.error(&field.path, ErrorLocation::Type, message);
        }
        match self.map_entry_problem(&node) {
            Ok(problems) => {
                for message in problems {
                    self.error(&field.path, ErrorLocation::Type, message);
                }
            }
            Err(NotGenerated) => {
                let message = "map_entry should not be set explicitly. Use map<KeyType, \
                               ValueType> instead.";
                let path = self.pool()[id].path.clone();
                self.error(&path, ErrorLocation::Type, message);
            }
        }
    }

    fn map_entry_problem(&self, node: &Message) -> Result<Vec<&'static str>, NotGenerated> {
        let pool = self.pool();
        let [key, value] = node.fields.as_slice() else {
            return Err(NotGenerated);
        };
        let (key, value) = (&pool[*key], &pool[*value]);
        let is_generated = node.extensions.is_empty()
            && node.extension_ranges.is_empty()
            && node.nested.is_empty()
            && node.enums.is_empty()
            && (key.label, key.number, key.name.as_str()) == (FieldLabel::Optional, 1, "key")
            && (value.label, value.number, value.name.as_str())
                == (FieldLabel::Optional, 2, "value");
        if !is_generated {
            return Err(NotGenerated);
        }
        let mut problems = Vec::new();
        match key.kind() {
            FieldType::Enum => problems.push("Key in map fields cannot be enum types."),
            FieldType::Float
            | FieldType::Double
            | FieldType::Message
            | FieldType::Group
            | FieldType::Bytes => {
                problems.push("Key in map fields cannot be float/double, bytes or message types.")
            }
            _ => {}
        }
        let first_value = value.enum_type.and_then(|e| pool[e].values.first());
        if first_value.is_some_and(|v| pool[*v].number != 0) {
            problems.push("Enum value in map must define 0 as the first value.");
        }
        Ok(problems)
    }

    fn validate_jstype(&mut self, field: &Field, jstype: Option<FieldJsType>) {
        let is_normal = matches!(jstype, None | Some(FieldJsType::JsNormal));
        let is_64_bit = matches!(field.value_kind(), ValueKind::Int64 | ValueKind::Uint64);
        if !is_normal && !is_64_bit {
            let message = "jstype is only allowed on int64, uint64, sint64, fixed64 or sfixed64 \
                           fields.";
            self.error(&field.path, ErrorLocation::Type, message);
        }
    }

    /// Checks an extension against the declarations in the extension range it
    /// uses.
    fn check_extension_declaration(&mut self, field: &Field) {
        let checked = self.owner.config.extension_declarations;
        let pool = self.pool();
        let Some(parent) = field.containing_type else {
            return;
        };
        let parent_name = pool[parent].full_name.clone();
        let is_custom = pool[pool[parent].file].name != DESCRIPTOR_FILE;
        let (name, number) = (&field.full_name, field.number);
        if is_options_type(&parent_name, &["google.protobuf"])
            || checked == ExtensionDeclarations::Ignore
            || checked == ExtensionDeclarations::CheckCustom && !is_custom
        {
            return;
        }
        let range = pool.extension_range_of(parent, number);
        let Some(options) = range.and_then(|range| range.settings.options.clone()) else {
            return;
        };
        let mut problems = Vec::new();
        let mut declarations = options.declaration.iter();
        match declarations.find(|d| d.number.unwrap_or(0) == number) {
            Some(declaration) if declaration.reserved == Some(true) => problems.push(format!(
                "Cannot use number {number} for extension field {name}, as it is reserved in the \
                 extension declarations for message {parent_name}."
            )),
            Some(declaration) => {
                let declared_type = declaration.r#type.as_deref().unwrap_or_default();
                if !declared_type.is_empty() && !self.has_errors() {
                    let expected =
                        if is_scalar_type_name(declared_type) || declared_type.starts_with('.') {
                            declared_type.to_string()
                        } else {
                            format!(".{declared_type}")
                        };
                    let actual = match (field.message_type, field.enum_type) {
                        (Some(id), _) => format!(".{}", pool[id].full_name),
                        (None, Some(id)) => format!(".{}", pool[id].full_name),
                        (None, None) => field.kind().proto_name().to_string(),
                    };
                    if expected != actual {
                        problems.push(format!(
                            "\"{parent_name}\" extension field {number} is expected to be type \
                             \"{expected}\", not \"{actual}\"."
                        ));
                    }
                }
                let expected = declaration.full_name.as_deref().unwrap_or_default();
                let actual = format!(".{name}");
                if !expected.is_empty() && expected != actual {
                    problems.push(format!(
                        "\"{parent_name}\" extension field {number} is expected to have field \
                         name \"{expected}\", not \"{actual}\"."
                    ));
                }
                let is_repeated = declaration.repeated == Some(true);
                if is_repeated != field.is_repeated() {
                    let expected = if is_repeated { "repeated" } else { "optional" };
                    problems.push(format!(
                        "\"{parent_name}\" extension field {number} is expected to be {expected}."
                    ));
                }
            }
            None if !options.declaration.is_empty()
                || options.verification == Some(VerificationState::Declaration) =>
            {
                problems.push(format!(
                    "Missing extension declaration for field {name} with number {number} in \
                     extendee message {parent_name}. An extension range must declare for all \
                     extension fields if its verification state is DECLARATION or there's any \
                     declaration in the range already. Otherwise, consider splitting up the \
                     range."
                ));
            }
            None => {}
        }
        for message in problems {
            self.error(&field.path, ErrorLocation::Extendee, message);
        }
    }

    // Enums.

    fn validate_enum(&mut self, id: EnumId) {
        let node = self.pool()[id].clone();
        let options = node.settings.options.clone().unwrap_or_default();
        let values: Vec<EnumValue> = node
            .values
            .iter()
            .map(|v| self.pool()[*v].clone())
            .collect();
        let allows_alias = options.allow_alias == Some(true);
        self.check_stripped_value_names(&node, &options, &values);
        self.check_custom_value_strings(&values, allows_alias);
        if !node.is_closed() && values.first().is_some_and(|v| v.number != 0) {
            let message = "The first enum value must be zero for open enums.";
            let path = &values[0].path;
            self.error_about(&node.full_name, path, ErrorLocation::Number, message);
        }
        if allows_alias {
            return;
        }
        let used: HashSet<i64> = values.iter().map(|v| i64::from(v.number)).collect();
        let mut first_names: HashMap<i32, &str> = HashMap::new();
        for value in &values {
            let Some(first) = first_names.get(&value.number) else {
                first_names.insert(value.number, &value.full_name);
                continue;
            };
            let mut next = i64::from(value.number) + 1;
            while used.contains(&next) {
                next += 1;
            }
            let mut message = format!(
                "\"{}\" uses the same enum value as \"{first}\". If this is intended, set \
                 'option allow_alias = true;' to the enum definition.",
                value.full_name
            );
            if next < i64::from(i32::MAX) {
                message.push_str(&format!(" The next available enum value is {next}."));
            }
            let path = &value.path;
            self.error_about(&node.full_name, path, ErrorLocation::Number, message);
        }
    }

    /// Values must stay distinct in languages that drop the enum name from
    /// value names.
    fn check_stripped_value_names(
        &mut self,
        node: &Enum,
        options: &EnumOptions,
        values: &[EnumValue],
    ) {
        let is_lenient = options.deprecated_legacy_json_field_conflicts == Some(true)
            && self.edition == Edition::PROTO2;
        let prefix = PrefixRemover::new(&node.name);
        let mut known: HashMap<String, &EnumValue> = HashMap::new();
        for value in values {
            let stripped = names::enum_value_to_pascal_case(prefix.remove(&value.name));
            let first = *known.entry(stripped).or_insert(value);
            if first.name == value.name || first.number == value.number {
                continue;
            }
            let message = format!(
                "Enum name {} has the same name as {} if you ignore case and strip out the enum \
                 name prefix (if any). (If you are using allow_alias, please assign the same \
                 number to each enum value name.)",
                value.name, first.name
            );
            if is_lenient {
                self.warning(&value.path, ErrorLocation::Name, message);
            } else {
                self.error(&value.path, ErrorLocation::Name, message);
            }
        }
    }

    /// Checks the strings set with `(pb.enumvalue.json)`.
    fn check_custom_value_strings(&mut self, values: &[EnumValue], allows_alias: bool) {
        const LOCATION: ErrorLocation = ErrorLocation::OptionValue;
        let customs: Vec<_> = values.iter().map(custom_json).collect();
        let quoted = |custom: Option<&String>| match custom {
            Some(text) => format!("\"{text}\""),
            None => "unset".to_string(),
        };
        let mut first_by_number: HashMap<i32, usize> = HashMap::new();
        let mut by_string: HashMap<String, &EnumValue> = HashMap::new();
        for (i, value) in values.iter().enumerate() {
            let custom = customs[i].as_ref();
            let string = custom.and_then(|json| json.string.as_ref());
            let primary = *first_by_number.entry(value.number).or_insert(i);
            let primary_string = customs[primary]
                .as_ref()
                .and_then(|json| json.string.as_ref());
            if allows_alias && string != primary_string {
                let message = format!(
                    "Alias values for number {} must have the same custom JSON string. \"{}\" has \
                     {} but primary alias \"{}\" has {}.",
                    value.number,
                    value.name,
                    quoted(string),
                    values[primary].name,
                    quoted(primary_string)
                );
                self.error(&value.path, LOCATION, message);
            }
            let custom = custom.map(|_| ("Custom", string.cloned().unwrap_or_default()));
            for (kind, text) in [("Default", value.name.clone())].into_iter().chain(custom) {
                let first = *by_string.entry(text.clone()).or_insert(value);
                if first.number != value.number {
                    let first_kind = if first.name == text {
                        "default"
                    } else {
                        "custom"
                    };
                    let message = format!(
                        "{kind} JSON string \"{text}\" conflicts with {first_kind} JSON string of \
                         \"{}\".",
                        first.name
                    );
                    self.error(&value.path, LOCATION, message);
                }
            }
        }
    }

    fn validate_enum_value(&mut self, id: EnumValueId) {
        let value = self.pool()[id].clone();
        let options = value.settings.options.as_ref();
        let support = options.and_then(|o| o.feature_support.as_ref());
        if let Some(support) = support.filter(|_| self.owner.config.check_feature_support) {
            if let Err(message) = features::validate_support(support, &value.full_name) {
                self.error(&value.path, ErrorLocation::OptionName, message);
            }
        }
        let Some(json) = custom_json(&value) else {
            return;
        };
        let text = json.string.unwrap_or_default();
        if text.contains('\0') {
            let message = "Custom JSON strings cannot contain embedded null characters.";
            self.error(&value.path, ErrorLocation::OptionValue, message);
        }
        let parsed = text
            .trim_matches(|c: char| c.is_ascii_whitespace())
            .parse::<i32>();
        if let Some(parsed) = parsed.ok().filter(|parsed| *parsed != value.number) {
            let message = format!(
                "Custom JSON string \"{text}\" parses as integer {parsed}, which does not match \
                 the enum value's number {}.",
                value.number
            );
            self.error(&value.path, ErrorLocation::OptionValue, message);
        }
    }

    fn validate_service(&mut self, id: ServiceId) {
        let options = self.pool()[self.file].settings.options.as_ref();
        let is_generic = options.is_some_and(|o| {
            o.cc_generic_services == Some(true) || o.java_generic_services == Some(true)
        });
        if self.is_lite(self.file) && is_generic {
            let path = self.pool()[id].path.clone();
            let message = "Files with optimize_for = LITE_RUNTIME cannot define services unless \
                           you set both options cc_generic_services and java_generic_services to \
                           false.";
            self.error(&path, ErrorLocation::Name, message);
        }
    }

    /// Finds names that clash with the messages generated for map fields.
    pub(super) fn detect_map_conflicts(&mut self, id: MessageId) {
        let node = self.pool()[id].clone();
        let mut nested: HashMap<String, MessageId> = HashMap::new();
        for child in &node.nested {
            let name = self.pool()[*child].name.clone();
            let first = *nested.entry(name.clone()).or_insert(*child);
            let is_map = self.pool().is_map_entry(first) || self.pool().is_map_entry(*child);
            if first != *child && is_map {
                let message = format!(
                    "Expanded map entry type {name} conflicts with an existing nested message \
                     type."
                );
                self.error(&node.path, ErrorLocation::Name, message);
                break;
            }
            self.detect_map_conflicts(*child);
        }
        let pool = self.pool();
        let fields = node.fields.iter().map(|id| (&pool[*id].name, "field"));
        let enums = node.enums.iter().map(|id| (&pool[*id].name, "enum type"));
        let oneofs = node.oneofs.iter().map(|id| (&pool[*id].name, "oneof type"));
        let conflicts: Vec<String> = fields
            .chain(enums)
            .chain(oneofs)
            .filter(|(name, _)| nested.get(*name).is_some_and(|m| pool.is_map_entry(*m)))
            .map(|(name, kind)| {
                format!("Expanded map entry type {name} conflicts with an existing {kind}.")
            })
            .collect();
        for message in conflicts {
            self.error(&node.path, ErrorLocation::Name, message);
        }
    }

    // Style and limits of newer editions.

    pub(super) fn validate_naming_style(&mut self, element: Element) {
        let style = self.pool().features_of(element).enforce_naming_style;
        let checks_collisions = match style {
            Some(EnforceNamingStyle::Style2024) => false,
            Some(EnforceNamingStyle::Style2026) => true,
            _ => return,
        };
        let pool = self.pool();
        let (kind, name, result) = match element {
            Element::File(id) => {
                let package = &pool[id].package;
                if package.is_empty() {
                    return;
                }
                (
                    "Package name",
                    package,
                    names::check_lower_snake_case(package),
                )
            }
            Element::Message(id) => {
                let name = &pool[id].name;
                ("Message name", name, names::check_title_case(name))
            }
            Element::Enum(id) => {
                let name = &pool[id].name;
                ("Enum name", name, names::check_title_case(name))
            }
            Element::EnumValue(id) => {
                let name = &pool[id].name;
                ("Enum value name", name, names::check_upper_snake_case(name))
            }
            Element::Oneof(id) => {
                let name = &pool[id].name;
                ("Oneof name", name, names::check_lower_snake_case(name))
            }
            Element::Field(id) => {
                let name = &pool[id].name;
                ("Field name", name, names::check_lower_snake_case(name))
            }
            Element::Service(id) => {
                let name = &pool[id].name;
                ("Service name", name, names::check_title_case(name))
            }
            Element::Method(id) => {
                let name = &pool[id].name;
                ("Method name", name, names::check_title_case(name))
            }
            Element::ExtensionRange(..) => return,
        };
        let mut messages = Vec::new();
        if let Err(problem) = result {
            messages.push(format!("{kind} {name} {problem}{STYLE_OPT_OUT}"));
        }
        let parent = match element {
            Element::Field(id) => pool[id].containing_type,
            Element::Oneof(id) => Some(pool[id].containing_type),
            _ => None,
        };
        if let Some(parent) = parent.filter(|_| checks_collisions) {
            let is_sibling = |name: &str| {
                pool.find_field_by_name(parent, name).is_some()
                    || pool.find_oneof_by_name(parent, name).is_some()
            };
            if let Err(problem) = names::check_no_accessor_collision(name, is_sibling) {
                messages.push(format!("{kind} {name} {problem}{COLLISION_OPT_OUT}"));
            }
        }
        let path = pool.path_of(element);
        for message in messages {
            self.error(&path, ErrorLocation::Name, message);
        }
    }

    pub(super) fn validate_limits(&mut self, element: Element) {
        let pool = self.pool();
        let limits = pool.features_of(element).enforce_proto_limits;
        if limits == Some(EnforceProtoLimits::LegacyNoExplicitLimits) {
            return;
        }
        let checks = match element {
            Element::Message(id) => {
                let node = &pool[id];
                let is_real = |oneof: &&OneofId| !pool.is_synthetic(**oneof);
                let oneofs = node.oneofs.iter().filter(is_real).count();
                vec![
                    (
                        "Message",
                        &node.name,
                        node.fields.len(),
                        LIMIT_FIELDS_PER_MESSAGE,
                        "fields",
                    ),
                    (
                        "Message",
                        &node.name,
                        oneofs,
                        LIMIT_ONEOFS_PER_MESSAGE,
                        "oneofs",
                    ),
                ]
            }
            Element::Oneof(id) => {
                let node = &pool[id];
                vec![(
                    "Oneof",
                    &node.name,
                    node.fields.len(),
                    LIMIT_FIELDS_PER_ONEOF,
                    "fields",
                )]
            }
            Element::Enum(id) => {
                let node = &pool[id];
                vec![(
                    "Enum",
                    &node.name,
                    node.values.len(),
                    LIMIT_VALUES_PER_ENUM,
                    "values",
                )]
            }
            _ => return,
        };
        let exceeded = checks
            .into_iter()
            .filter(|(_, _, count, limit, _)| count > limit);
        let messages: Vec<String> = exceeded
            .map(|(kind, name, _, limit, what)| {
                format!(
                    "{kind} name {name} should not contain more than {limit} \
                     {what}{LIMITS_OPT_OUT}"
                )
            })
            .collect();
        let path = pool.path_of(element);
        for message in messages {
            self.error(&path, ErrorLocation::Name, message);
        }
    }

    /// Nested types cannot be exported when the default visibility is
    /// `STRICT`.
    pub(super) fn validate_visibility(&mut self, elements: &[Element]) {
        let pool = self.pool();
        let is_strict = |features: &FeatureSet, visibility: Visibility| {
            visibility == Visibility::Export
                && features.default_symbol_visibility == Some(DefaultSymbolVisibility::Strict)
        };
        let mut problems = Vec::new();
        for element in elements {
            let Element::Message(id) = element else {
                continue;
            };
            let node = &pool[*id];
            if node.containing_type.is_some() && is_strict(&node.settings.features, node.visibility)
            {
                let message = format!(
                    "\"{}\" is a nested message and cannot be `export` with STRICT \
                     default_symbol_visibility. It must be moved to top-level, ideally in its \
                     own file in order to be `export`.",
                    node.full_name
                );
                problems.push((node.path.clone(), message));
            }
        }
        for element in elements {
            let Element::Enum(id) = element else {
                continue;
            };
            let node = &pool[*id];
            let Some(parent) = node.containing_type else {
                continue;
            };
            if is_strict(&node.settings.features, node.visibility)
                && !self.is_enum_namespace(parent)
            {
                let name = &node.full_name;
                let message = format!(
                    "\"{name}\" is a nested enum and cannot be marked `export` with STRICT \
                     default_symbol_visibility. It must be moved to top-level, ideally in its \
                     own file in order to be `export`. For C++ namespacing of enums in a \
                     messages use: `local message <OuterNamespace> {{ export enum {name} {{...}} \
                     reserved 1 to max; }}`"
                );
                problems.push((node.path.clone(), message));
            }
        }
        for (path, message) in problems {
            self.error(&path, ErrorLocation::Symbol, message);
        }
    }

    /// Whether the message only exists to give enums a scope.
    fn is_enum_namespace(&self, id: MessageId) -> bool {
        let node = &self.pool()[id];
        let default = self.pool()[self.file]
            .settings
            .features
            .default_symbol_visibility;
        let is_local_by_default = matches!(
            default,
            Some(DefaultSymbolVisibility::Strict | DefaultSymbolVisibility::LocalAll)
        );
        let is_local = match node.visibility {
            Visibility::Local => true,
            Visibility::Unset => is_local_by_default,
            Visibility::Export => false,
        };
        node.containing_type.is_none()
            && is_local
            && node.reserved_ranges == [(1, MAX_FIELD_NUMBER + 1)]
    }
}

/// A map entry that was not made from `map<...>` syntax.
struct NotGenerated;

fn custom_json(value: &EnumValue) -> Option<builtin::EnumValueJson> {
    let options = value.settings.options.as_ref()?;
    builtin::enum_value_json(&options.unknown_fields)
}
