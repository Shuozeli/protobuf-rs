//! Interprets `option name = value` once the names in the file are known.

use crate::schema::wire::DescriptorMessage;

use super::*;
use crate::analyzer::dynamic::DynamicMessage;
use crate::analyzer::text_format::{self, TypeFinder};

const UNINTERPRETED_OPTION_NUMBER: i32 = 999;
const ANY_URL_PREFIXES: [&str; 2] = ["type.googleapis.com/", "type.googleprod.com/"];

/// Options of an element as written in the source.
pub(super) struct PendingOptions {
    pub(super) element: Element,
    pub(super) scope: String,
    /// Path of the options message.
    pub(super) path: Vec<i32>,
    pub(super) uninterpreted: Vec<UninterpretedOption>,
}

/// An options message of `descriptor.proto`.
pub(crate) trait ElementOptions: DescriptorMessage + Clone {
    fn settings_mut(pool: &mut DescriptorPool, element: Element) -> &mut Settings<Self>;
    fn uninterpreted_option_mut(&mut self) -> &mut Vec<UninterpretedOption>;
    fn features_mut(&mut self) -> &mut Option<FeatureSet>;
}

macro_rules! element_options {
    ($($options:ident: $element:pat => $pool:ident $settings:expr;)*) => {
        $(
            impl ElementOptions for $options {
                fn settings_mut($pool: &mut DescriptorPool, element: Element) -> &mut Settings<Self> {
                    match element {
                        $element => &mut $settings,
                        _ => unreachable!("elements only have options of their own type"),
                    }
                }

                fn uninterpreted_option_mut(&mut self) -> &mut Vec<UninterpretedOption> {
                    &mut self.uninterpreted_option
                }

                fn features_mut(&mut self) -> &mut Option<FeatureSet> {
                    &mut self.features
                }
            }
        )*
    };
}

element_options! {
    FileOptions: Element::File(id) => pool pool[id].settings;
    MessageOptions: Element::Message(id) => pool pool[id].settings;
    EnumOptions: Element::Enum(id) => pool pool[id].settings;
    EnumValueOptions: Element::EnumValue(id) => pool pool[id].settings;
    OneofOptions: Element::Oneof(id) => pool pool[id].settings;
    FieldOptions: Element::Field(id) => pool pool[id].settings;
    ExtensionRangeOptions: Element::ExtensionRange(id, i) => pool pool[id].extension_ranges[i].settings;
    ServiceOptions: Element::Service(id) => pool pool[id].settings;
    MethodOptions: Element::Method(id) => pool pool[id].settings;
}

/// Calls a method that is generic over the options type of an element.
macro_rules! call_with_options_type {
    ($self:ident.$method:ident($element:expr $(, $arg:expr)*)) => {
        match $element {
            Element::File(_) => $self.$method::<FileOptions>($element $(, $arg)*),
            Element::Message(_) => $self.$method::<MessageOptions>($element $(, $arg)*),
            Element::Enum(_) => $self.$method::<EnumOptions>($element $(, $arg)*),
            Element::EnumValue(_) => $self.$method::<EnumValueOptions>($element $(, $arg)*),
            Element::Oneof(_) => $self.$method::<OneofOptions>($element $(, $arg)*),
            Element::Field(_) => $self.$method::<FieldOptions>($element $(, $arg)*),
            Element::ExtensionRange(..) => {
                $self.$method::<ExtensionRangeOptions>($element $(, $arg)*)
            }
            Element::Service(_) => $self.$method::<ServiceOptions>($element $(, $arg)*),
            Element::Method(_) => $self.$method::<MethodOptions>($element $(, $arg)*),
        }
    };
}
pub(super) use call_with_options_type;

/// Which options a pass over all elements interprets. Features must be known
/// before extensions can be, because they decide how extensions are encoded.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Pass {
    BuiltinNames,
    ExtensionNames,
}

struct OptionError {
    location: ErrorLocation,
    message: String,
}

fn name_error(message: String) -> OptionError {
    OptionError {
        location: ErrorLocation::OptionName,
        message,
    }
}

fn value_error(message: String) -> OptionError {
    OptionError {
        location: ErrorLocation::OptionValue,
        message,
    }
}

/// Where the options of the source ended up in the options messages.
#[derive(Default)]
struct InterpretedPaths {
    paths: HashMap<Vec<i32>, Vec<i32>>,
    repeated_counts: HashMap<Vec<i32>, i32>,
}

/// The options message being filled.
struct Target<'t> {
    type_name: &'static str,
    path: &'t [i32],
    scope: &'t str,
    /// Options interpreted so far, besides those of earlier passes.
    fields: UnknownFieldSet,
}

impl FileBuilder<'_, '_> {
    pub(super) fn interpret_options(&mut self) {
        let pending = std::mem::take(&mut self.pending_options);
        let mut paths = InterpretedPaths::default();
        for options in &pending {
            let element = options.element;
            call_with_options_type!(self.interpret_element(
                element,
                options,
                Pass::BuiltinNames,
                &mut paths
            ));
        }
        self.resolve_features();
        for options in &pending {
            let element = options.element;
            call_with_options_type!(self.interpret_element(
                element,
                options,
                Pass::ExtensionNames,
                &mut paths
            ));
        }
        let file = self.file;
        if let Some(info) = &mut self.pool_mut()[file].source_code_info {
            paths.update_source_code_info(info);
        }
    }

    fn interpret_element<O: ElementOptions>(
        &mut self,
        element: Element,
        pending: &PendingOptions,
        pass: Pass,
        paths: &mut InterpretedPaths,
    ) {
        let Some(mut options) = O::settings_mut(self.pool_mut(), element).options.clone() else {
            return;
        };
        let mut target = Target {
            type_name: O::FULL_NAME,
            path: &pending.path,
            scope: &pending.scope,
            fields: std::mem::take(options.unknown_fields_mut()),
        };
        for (i, option) in pending.uninterpreted.iter().enumerate() {
            let source_path = child_path(&pending.path, UNINTERPRETED_OPTION_NUMBER, i);
            let result = self.interpret_option(&mut target, option, pass, &source_path, paths);
            if let Err(error) = result {
                self.error(&source_path, error.location, error.message);
                return;
            }
        }
        let mut bytes = options.to_bytes();
        target.fields.encode(&mut bytes);
        let Ok(mut options) = O::from_bytes(&bytes) else {
            let message = "Some options could not be correctly parsed using the proto \
                           descriptors compiled into this binary.";
            self.error(&pending.path, ErrorLocation::Other, message);
            return;
        };
        let has_unknown_features = options
            .features_mut()
            .as_ref()
            .is_some_and(|f| !f.unknown_fields.is_empty());
        let has_unknown = has_unknown_features || !options.unknown_fields_mut().is_empty();
        if self.owner.config.use_builtin_descriptors && has_unknown {
            options = builtin::with_known_extensions(options);
        }
        O::settings_mut(self.pool_mut(), element).options = Some(options);
    }

    /// The pool that describes an options message: the one being built if it
    /// has `descriptor.proto`, else the embedded one.
    fn options_pool(&self, is_builtin: bool) -> &DescriptorPool {
        if is_builtin {
            builtin::pool()
        } else {
            self.pool()
        }
    }

    fn interpret_option(
        &mut self,
        target: &mut Target,
        option: &UninterpretedOption,
        pass: Pass,
        source_path: &[i32],
        paths: &mut InterpretedPaths,
    ) -> Result<(), OptionError> {
        let is_extension_pass = pass == Pass::ExtensionNames;
        let Some(first) = option.name.first() else {
            return match pass {
                Pass::BuiltinNames => Ok(()),
                Pass::ExtensionNames => Err(name_error("Option must have a name.".to_string())),
            };
        };
        if first.name_part.as_deref() == Some("uninterpreted_option") {
            return match pass {
                Pass::BuiltinNames => Ok(()),
                Pass::ExtensionNames => Err(name_error(
                    "Option must not use reserved name \"uninterpreted_option\".".to_string(),
                )),
            };
        }
        if first.is_extension != is_extension_pass {
            return Ok(());
        }

        let is_builtin = !matches!(
            self.find_symbol_in_any_file(target.type_name),
            Some(Symbol::Message(_))
        );
        let (chain, display_name) = self.find_option_fields(target, option, is_builtin)?;
        let Some((field, parents)) = chain.split_last() else {
            return Ok(());
        };
        let mut destination = target.path.to_vec();
        destination.extend(chain.iter().map(|field| field.number));
        if field.is_repeated() {
            let count = paths
                .repeated_counts
                .entry(destination.clone())
                .or_insert(0);
            destination.push(*count);
            *count += 1;
        } else if is_set(&target.fields, &chain) {
            let message = format!("Option \"{display_name}\" was already set.");
            return Err(name_error(message));
        }

        let mut value = self.option_value(field, option, is_builtin)?;
        let mut number = field.number;
        for parent in parents.iter().rev() {
            let mut fields = UnknownFieldSet::default();
            fields.push(number as u32, value);
            value = match parent.kind() {
                FieldType::Group => UnknownValue::Group(fields),
                _ => UnknownValue::LengthDelimited(fields.to_bytes()),
            };
            number = parent.number;
        }
        target.fields.push(number as u32, value);
        paths.paths.insert(source_path.to_vec(), destination);
        Ok(())
    }

    /// Resolves the parts of an option name. Also returns the name for use in
    /// messages.
    fn find_option_fields(
        &mut self,
        target: &Target,
        option: &UninterpretedOption,
        is_builtin: bool,
    ) -> Result<(Vec<Field>, String), OptionError> {
        let pool = self.options_pool(is_builtin);
        let mut message = pool.find_message(target.type_name);
        let first = &option.name[0];
        let is_feature = !first.is_extension && first.name_part.as_deref() == Some("features");
        let mut display_name = String::new();
        let mut chain: Vec<Field> = Vec::new();
        for (i, part) in option.name.iter().enumerate() {
            self.hidden_name = None;
            let name = part.name_part.as_deref().unwrap_or_default();
            if i > 0 {
                display_name.push('.');
            }
            let (field, is_foreign) = if part.is_extension {
                display_name.push_str(&format!("({name})"));
                let found = match self.lookup_symbol(name, target.scope, LookupMode::All) {
                    Some(Symbol::Field(id)) => Some(self.pool()[id].clone()),
                    _ => None,
                };
                (found, is_builtin)
            } else {
                display_name.push_str(name);
                let pool = self.options_pool(is_builtin);
                let found = message.and_then(|m| pool.find_field_by_name(m, name));
                (found.map(|id| pool[id].clone()), false)
            };
            let Some(field) = field else {
                return Err(name_error(self.unknown_option_message(&display_name)));
            };
            if is_foreign || field.containing_type != message {
                let pool = self.options_pool(is_builtin);
                let message_name = message.map(|m| pool[m].name.as_str());
                return Err(name_error(format!(
                    "Option field \"{display_name}\" is not a field or extension of message \
                     \"{}\".",
                    message_name.unwrap_or_default()
                )));
            }
            if is_feature && !is_builtin && field.file == self.file {
                return Err(name_error(format!(
                    "Feature \"{display_name}\" can't be used in the same file it's defined in."
                )));
            }
            if i + 1 < option.name.len() {
                if field.value_kind() != ValueKind::Message {
                    return Err(name_error(format!(
                        "Option \"{display_name}\" is an atomic type, not a message."
                    )));
                }
                if field.is_repeated() {
                    return Err(name_error(format!(
                        "Option field \"{display_name}\" is a repeated message. Repeated message \
                         options must be initialized using an aggregate value."
                    )));
                }
                message = field.message_type;
            }
            chain.push(field);
        }
        Ok((chain, display_name))
    }

    fn unknown_option_message(&self, name: &str) -> String {
        match &self.hidden_name {
            Some(hidden) => format!(
                "Option \"{name}\" is resolved to \"({hidden})\", which is not defined. The \
                 innermost scope is searched first in name resolution. Consider using a leading \
                 '.'(i.e., \"(.{}\") to start from the outermost scope.",
                &name[1..]
            ),
            None => format!(
                "Option \"{name}\" unknown. Ensure that your proto definition file imports the \
                 proto which defines the option (i.e. via import option after edition 2024)."
            ),
        }
    }

    fn option_value(
        &mut self,
        field: &Field,
        option: &UninterpretedOption,
        is_builtin: bool,
    ) -> Result<UnknownValue, OptionError> {
        let name = &field.full_name;
        let identifier = option.identifier_value.as_deref();
        Ok(match field.value_kind() {
            ValueKind::Int32 => {
                let (min, max) = (i32::MIN.into(), i32::MAX as u64);
                let value = signed_value(option, "int32", name, min, max)? as i32;
                match field.kind() {
                    FieldType::Sfixed32 => UnknownValue::Fixed32(value as u32),
                    FieldType::Sint32 => {
                        UnknownValue::Varint(u64::from(((value << 1) ^ (value >> 31)) as u32))
                    }
                    _ => UnknownValue::Varint(i64::from(value) as u64),
                }
            }
            ValueKind::Int64 => {
                let value = signed_value(option, "int64", name, i64::MIN, i64::MAX as u64)?;
                match field.kind() {
                    FieldType::Sfixed64 => UnknownValue::Fixed64(value as u64),
                    FieldType::Sint64 => {
                        UnknownValue::Varint(((value << 1) ^ (value >> 63)) as u64)
                    }
                    _ => UnknownValue::Varint(value as u64),
                }
            }
            ValueKind::Uint32 => {
                let value = unsigned_value(option, "uint32", name, u32::MAX.into())?;
                match field.kind() {
                    FieldType::Fixed32 => UnknownValue::Fixed32(value as u32),
                    _ => UnknownValue::Varint(value),
                }
            }
            ValueKind::Uint64 => {
                let value = unsigned_value(option, "uint64", name, u64::MAX)?;
                match field.kind() {
                    FieldType::Fixed64 => UnknownValue::Fixed64(value),
                    _ => UnknownValue::Varint(value),
                }
            }
            ValueKind::Float => {
                let value = float_value(option, "float", name, |v| v as f32, |v| v as f32)?;
                let value = value.unwrap_or(option.double_value.unwrap_or_default() as f32);
                UnknownValue::Fixed32(value.to_bits())
            }
            ValueKind::Double => {
                let value = float_value(option, "double", name, |v| v as f64, |v| v as f64)?;
                let value = value.unwrap_or(option.double_value.unwrap_or_default());
                UnknownValue::Fixed64(value.to_bits())
            }
            ValueKind::Bool => match identifier {
                Some("true") => UnknownValue::Varint(1),
                Some("false") => UnknownValue::Varint(0),
                Some(_) => {
                    return Err(value_error(format!(
                        "Value must be \"true\" or \"false\" for boolean option \"{name}\"."
                    )))
                }
                None => {
                    return Err(value_error(format!(
                        "Value must be identifier for boolean option \"{name}\"."
                    )))
                }
            },
            ValueKind::Enum => {
                let number = self.enum_option_value(field, identifier, is_builtin)?;
                UnknownValue::Varint(i64::from(number) as u64)
            }
            ValueKind::String => match &option.string_value {
                Some(bytes) => UnknownValue::LengthDelimited(bytes.clone()),
                None => {
                    return Err(value_error(format!(
                        "Value must be quoted string for string option \"{name}\"."
                    )))
                }
            },
            ValueKind::Message => self.message_option_value(field, option, is_builtin)?,
        })
    }

    fn enum_option_value(
        &mut self,
        field: &Field,
        identifier: Option<&str>,
        is_builtin: bool,
    ) -> Result<i32, OptionError> {
        let name = &field.full_name;
        let (Some(identifier), Some(enum_type)) = (identifier, field.enum_type) else {
            return Err(value_error(format!(
                "Value must be identifier for enum-valued option \"{name}\"."
            )));
        };
        let node = &self.options_pool(is_builtin)[enum_type];
        let enum_name = node.full_name.clone();
        let mut hint = "";
        if is_builtin {
            let pool = self.options_pool(is_builtin);
            if let Some(value) = pool.find_enum_value_by_name(enum_type, identifier) {
                return Ok(pool[value].number);
            }
        } else {
            let scope = &enum_name[..enum_name.len() - node.name.len()];
            let symbol = self.find_symbol_in_any_file(&format!("{scope}{identifier}"));
            if let Some(Symbol::EnumValue(value)) = symbol {
                let value = &self.pool()[value];
                if value.parent == enum_type {
                    return Ok(value.number);
                }
                hint = " This appears to be a value from a sibling type.";
            }
        }
        Err(value_error(format!(
            "Enum type \"{enum_name}\" has no value named \"{identifier}\" for option \
             \"{name}\".{hint}"
        )))
    }

    fn message_option_value(
        &mut self,
        field: &Field,
        option: &UninterpretedOption,
        is_builtin: bool,
    ) -> Result<UnknownValue, OptionError> {
        let name = &field.name;
        let (Some(text), Some(message_type)) = (&option.aggregate_value, field.message_type) else {
            return Err(value_error(format!(
                "Option \"{}\" is a message. To set the entire message, use syntax like \
                 \"{name} = {{ <proto text format> }}\". To set fields within it, use syntax \
                 like \"{name}.foo = value\".",
                field.full_name
            )));
        };
        let mut finder = OptionTypeFinder {
            builder: self,
            is_builtin,
        };
        let (message, errors) = text_format::parse(&mut finder, message_type, text.as_bytes());
        let Some(message) = message else {
            let errors = errors.into_iter().filter(|e| !e.is_warning);
            let errors: Vec<String> = errors.map(|e| e.message).collect();
            return Err(value_error(format!(
                "Error while parsing option value for \"{name}\": {}",
                errors.join("; ")
            )));
        };
        let bytes = DynamicMessage::to_bytes(&message, self.options_pool(is_builtin));
        Ok(match field.kind() {
            FieldType::Group => {
                UnknownValue::Group(UnknownFieldSet::from_bytes(&bytes).unwrap_or_default())
            }
            _ => UnknownValue::LengthDelimited(bytes),
        })
    }
}

/// Looks up names inside message values of options.
struct OptionTypeFinder<'f, 'b, 'a> {
    builder: &'f mut FileBuilder<'b, 'a>,
    is_builtin: bool,
}

impl TypeFinder for OptionTypeFinder<'_, '_, '_> {
    fn pool(&self) -> &DescriptorPool {
        self.builder.options_pool(self.is_builtin)
    }

    fn find_extension(&mut self, message: MessageId, name: &str) -> Option<FieldId> {
        if self.is_builtin {
            return None;
        }
        let scope = self.pool()[message].full_name.clone();
        let symbol = self.builder.lookup_symbol(name, &scope, LookupMode::All)?;
        let pool = self.builder.pool();
        match symbol {
            Symbol::Field(id) => (pool[id].containing_type == Some(message)).then_some(id),
            Symbol::Message(foreign) if pool.is_message_set(message) => {
                let mut extensions = pool[foreign].extensions.iter().copied();
                extensions.find(|id| {
                    let field = &pool[*id];
                    field.containing_type == Some(message)
                        && field.kind() == FieldType::Message
                        && field.label == FieldLabel::Optional
                        && field.message_type == Some(foreign)
                })
            }
            _ => None,
        }
    }

    fn find_any_type(&mut self, url_prefix: &str, name: &str) -> Option<MessageId> {
        if self.is_builtin || !ANY_URL_PREFIXES.contains(&url_prefix) {
            return None;
        }
        match self.builder.find_symbol(name) {
            Some(Symbol::Message(id)) => Some(id),
            _ => None,
        }
    }
}

/// Whether the innermost field of the chain has a value.
fn is_set(fields: &UnknownFieldSet, chain: &[Field]) -> bool {
    let Some((field, inner)) = chain.split_first() else {
        return false;
    };
    let mut values = fields
        .fields
        .iter()
        .filter(|f| f.number == field.number as u32);
    if inner.is_empty() {
        return values.next().is_some();
    }
    values.any(|value| match &value.value {
        UnknownValue::Group(group) => is_set(group, inner),
        UnknownValue::LengthDelimited(bytes) => {
            UnknownFieldSet::from_bytes(bytes).is_ok_and(|fields| is_set(&fields, inner))
        }
        _ => false,
    })
}

fn signed_value(
    option: &UninterpretedOption,
    type_name: &str,
    option_name: &str,
    min: i64,
    max: u64,
) -> Result<i64, OptionError> {
    match (option.positive_int_value, option.negative_int_value) {
        (Some(value), _) if value <= max => Ok(value as i64),
        (None, Some(value)) if value >= min => Ok(value),
        (None, None) => Err(value_error(format!(
            "Value must be integer, from {min} to {max}, for {type_name} option \
             \"{option_name}\"."
        ))),
        _ => Err(value_error(format!(
            "Value out of range, {min} to {max}, for {type_name} option \"{option_name}\"."
        ))),
    }
}

fn unsigned_value(
    option: &UninterpretedOption,
    type_name: &str,
    option_name: &str,
    max: u64,
) -> Result<u64, OptionError> {
    match option.positive_int_value {
        Some(value) if value <= max => Ok(value),
        Some(_) => Err(value_error(format!(
            "Value out of range, 0 to {max}, for {type_name} option \"{option_name}\"."
        ))),
        None => Err(value_error(format!(
            "Value must be integer, from 0 to {max}, for {type_name} option \"{option_name}\"."
        ))),
    }
}

/// `None` when the option has a floating point value.
fn float_value<T: From<f32>>(
    option: &UninterpretedOption,
    type_name: &str,
    option_name: &str,
    from_unsigned: impl Fn(u64) -> T,
    from_signed: impl Fn(i64) -> T,
) -> Result<Option<T>, OptionError> {
    if option.double_value.is_some() {
        return Ok(None);
    }
    if let Some(value) = option.positive_int_value {
        return Ok(Some(from_unsigned(value)));
    }
    if let Some(value) = option.negative_int_value {
        return Ok(Some(from_signed(value)));
    }
    match option.identifier_value.as_deref() {
        Some("inf") => Ok(Some(T::from(f32::INFINITY))),
        Some("nan") => Ok(Some(T::from(f32::NAN))),
        _ => Err(value_error(format!(
            "Value must be number for {type_name} option \"{option_name}\"."
        ))),
    }
}

impl InterpretedPaths {
    /// Moves the locations of interpreted options to where they are now, and
    /// drops the locations of the parts of their names and values.
    fn update_source_code_info(&self, info: &mut SourceCodeInfo) {
        if self.paths.is_empty() {
            return;
        }
        let mut moved: Option<Vec<i32>> = None;
        info.location.retain_mut(|location| {
            if moved
                .as_ref()
                .is_some_and(|path| location.path.starts_with(path))
            {
                return false;
            }
            moved = None;
            if let Some(destination) = self.paths.get(&location.path) {
                let source = std::mem::replace(&mut location.path, destination.clone());
                moved = Some(source);
            }
            true
        });
    }
}
