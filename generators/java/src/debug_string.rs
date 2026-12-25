//! Elements in the syntax of `.proto` files, for comments. Only the first line
//! of what `protoc` calls the debug string is needed.

use protoc_rs_analyzer::builtin_pool;
use protoc_rs_analyzer::dynamic::DynamicMessage;
use protoc_rs_analyzer::pool::{
    DefaultValue, DescriptorPool, Element, EnumValueId, Field, FieldId, MessageId, MethodId,
};
use protoc_rs_analyzer::text_format;
use protoc_rs_generator::number_format::{c_escape, simple_dtoa, simple_ftoa};
use protoc_rs_schema::{Edition, FieldLabel, FieldType};

/// First line of the declaration of a field, or of the `extend` block around
/// an extension.
pub fn field_line(pool: &DescriptorPool, id: FieldId) -> String {
    let field = &pool[id];
    if field.is_extension {
        let extended = field.containing_type.map(|id| pool[id].full_name.as_str());
        return format!("extend .{} {{ ... }}", extended.unwrap_or_default());
    }
    let is_legacy = pool[field.file].edition < Edition::V2023;
    let is_group = field.kind() == FieldType::Group && is_legacy;
    let type_name = if is_group {
        "group".to_string()
    } else {
        field_type(pool, id)
    };
    let name = match field.message_type {
        Some(message) if is_group => &pool[message].name,
        _ => &field.name,
    };
    let start = format!("{}{type_name} {name} = {}", label(pool, id), field.number);
    let mut brackets = Vec::new();
    if field.has_default_value {
        brackets.push(format!("default = {}", default_value(pool, field)));
    }
    if field.has_json_name {
        brackets.push(format!(
            "json_name = \"{}\"",
            c_escape(field.json_name.as_bytes())
        ));
    }
    if let Some(ctype) = field.legacy_ctype {
        brackets.push(format!("ctype = {}", ctype.value_name()));
    }
    brackets.extend(option_texts(pool, Element::Field(id)));
    let end = if is_group { " { ... }" } else { ";" };
    with_options(&start, &brackets, end)
}

/// First line of an enum value.
pub fn enum_value_line(pool: &DescriptorPool, id: EnumValueId) -> String {
    let value = &pool[id];
    let start = format!("{} = {}", value.name, value.number);
    with_options(&start, &option_texts(pool, Element::EnumValue(id)), ";")
}

/// First line of a method.
pub fn method_line(pool: &DescriptorPool, id: MethodId) -> String {
    let method = &pool[id];
    let type_name = |id: Option<MessageId>, is_streaming| {
        let prefix = if is_streaming { "stream " } else { "" };
        let name = id.map(|id| pool[id].full_name.as_str());
        format!("({prefix}.{})", name.unwrap_or_default())
    };
    let input = type_name(method.input_type, method.client_streaming);
    let output = type_name(method.output_type, method.server_streaming);
    let has_options = !option_texts(pool, Element::Method(id)).is_empty();
    let end = if has_options { " { ... }" } else { ";" };
    format!("rpc {}{input} returns {output}{end}", method.name)
}

/// Adds options in brackets. They break the line when one is a message.
fn with_options(start: &str, options: &[String], end: &str) -> String {
    if options.is_empty() {
        return format!("{start}{end}");
    }
    let text = format!("{start} [{}]{end}", options.join(", "));
    match text.split_once('\n') {
        Some((line, _)) => format!("{line} ... }}"),
        None => text,
    }
}

fn label(pool: &DescriptorPool, id: FieldId) -> &'static str {
    let field = &pool[id];
    let edition = pool[field.file].edition;
    let has_plain_syntax = match edition {
        Edition::PROTO2 => field.containing_oneof.is_some(),
        Edition::PROTO3 => !field.proto3_optional,
        _ => true,
    };
    if pool.is_map(id) {
        ""
    } else if field.is_repeated() {
        "repeated "
    } else if has_plain_syntax {
        ""
    } else if field.label == FieldLabel::Required {
        "required "
    } else {
        "optional "
    }
}

fn field_type(pool: &DescriptorPool, id: FieldId) -> String {
    let field = &pool[id];
    match (field.message_type, field.enum_type) {
        (Some(message), _) if pool.is_map(id) => {
            let types = pool[message].fields.iter().map(|id| field_type(pool, *id));
            format!("map<{}>", types.collect::<Vec<_>>().join(", "))
        }
        (Some(message), _) => format!(".{}", pool[message].full_name),
        (_, Some(id)) => format!(".{}", pool[id].full_name),
        _ => {
            let name = field.kind().value_name().to_ascii_lowercase();
            name.trim_start_matches("type_").to_string()
        }
    }
}

fn default_value(pool: &DescriptorPool, field: &Field) -> String {
    match &field.default_value {
        DefaultValue::Int32(v) => v.to_string(),
        DefaultValue::Int64(v) => v.to_string(),
        DefaultValue::Uint32(v) => v.to_string(),
        DefaultValue::Uint64(v) => v.to_string(),
        DefaultValue::Double(v) => simple_dtoa(*v),
        DefaultValue::Float(v) => simple_ftoa(*v),
        DefaultValue::Bool(v) => v.to_string(),
        DefaultValue::Enum(id) => pool[*id].name.clone(),
        DefaultValue::String(bytes) => format!("\"{}\"", c_escape(bytes)),
        DefaultValue::Unset => String::new(),
    }
}

/// All options of an element as `name = value`.
fn option_texts(pool: &DescriptorPool, element: Element) -> Vec<String> {
    let Some((type_name, bytes)) = pool.options_bytes(element) else {
        return Vec::new();
    };
    // Custom options are only known where descriptor.proto was imported.
    let known = pool.find_message(type_name).map(|id| (pool, id));
    let builtin = builtin_pool();
    let known = known.or_else(|| Some((builtin, builtin.find_message(type_name)?)));
    let options = known.and_then(|(pool, message_type)| {
        let options = DynamicMessage::from_bytes(pool, message_type, &bytes).ok()?;
        Some(text_format::print(pool, &options))
    });
    let options = options.unwrap_or_default();
    let mut lines = options.lines();
    let mut texts = Vec::new();
    while let Some(line) = lines.next() {
        if line.starts_with(|c: char| c.is_ascii_digit()) {
            // Fields after this one are unknown, too.
            break;
        }
        let (name, value) = match line.split_once(": ") {
            Some((name, value)) => (name, value),
            None => (line.trim_end_matches(" {"), "{\n"),
        };
        let extension = name.strip_prefix('[').and_then(|n| n.strip_suffix(']'));
        let name = extension.map_or(name.to_string(), |name| format!("(.{name})"));
        texts.push(format!("{name} = {value}"));
        if value == "{\n" {
            lines.by_ref().find(|line| *line == "}");
        }
    }
    texts
}
