//! Documentation comments.

use crate::analyzer::pool::{Element, EnumId, EnumValueId, FieldId, MessageId};
use crate::generator::{source_location, Printer};
use crate::languages::php::debug_string::{enum_value_line, field_line};
use crate::languages::php::names::{camel_case, enum_class_name, message_class_name};
use crate::languages::php::type_names::{documented_getter_type, documented_setter_type};
use crate::languages::php::Context;

/// Escapes the end of comments and tags.
fn escape(text: &str) -> String {
    text.replace('@', "\\@").replace("*/", "{@*}")
}

/// Writes the comments of an element without empty lines. True if there are
/// any.
fn write_body(context: Context, printer: &mut Printer, element: Element, indent: &str) -> bool {
    let path = context.pool.path_of(element);
    let Some(location) = source_location(context.pool, context.file, &path) else {
        return false;
    };
    let comments = [&location.leading_comments, &location.trailing_comments];
    let mut comments = comments.into_iter().flatten();
    let Some(comment) = comments.find(|comment| !comment.is_empty()) else {
        return false;
    };
    for line in escape(comment).split('\n').filter(|line| !line.is_empty()) {
        // A slash after the asterisk would end the comment.
        let space = if indent.is_empty() && line.starts_with('/') {
            " "
        } else {
            ""
        };
        let variables = [("space", space), ("indent", indent), ("line", line)];
        printer.print(&variables, " *^space^^indent^^line^\n");
    }
    true
}

/// Writes the comments of an element and an empty line.
fn write_source_comment(context: Context, printer: &mut Printer, element: Element) {
    if write_body(context, printer, element, "") {
        printer.print(&[], " *\n");
    }
}

fn write_deprecation(printer: &mut Printer, deprecated: Option<bool>) {
    if deprecated == Some(true) {
        printer.print(&[], " * @deprecated\n");
    }
}

pub(crate) fn write_message_comment(context: Context, printer: &mut Printer, id: MessageId) {
    let node = &context.pool[id];
    let options = node.settings.options.as_ref();
    printer.print(&[], "/**\n");
    write_source_comment(context, printer, Element::Message(id));
    write_deprecation(printer, options.and_then(|options| options.deprecated));
    printer.print(
        &[("name", &node.full_name)],
        " * Generated from protobuf message <code>^name^</code>\n */\n",
    );
}

pub(crate) fn write_constructor_comment(context: Context, printer: &mut Printer, id: MessageId) {
    printer.print(
        &[],
        r#"/**
 * Constructor.
 *
 * @param array $data {
 *     Optional. Data for populating the Message object.
 *
"#,
    );
    for id in &context.pool[id].fields {
        let field_type = documented_setter_type(context, *id);
        printer.print(
            &[("type", &field_type), ("name", &context.pool[*id].name)],
            " *     @type ^type^ $^name^\n",
        );
        write_body(context, printer, Element::Field(*id), "          ");
    }
    printer.print(&[], " * }\n */\n");
}

fn write_field_line(context: Context, printer: &mut Printer, id: FieldId) {
    write_source_comment(context, printer, Element::Field(id));
    printer.print(
        &[("line", &escape(&field_line(context.pool, id)))],
        " * Generated from protobuf field <code>^line^</code>\n",
    );
}

/// Ends the comment for a member of a field.
fn write_field_end(context: Context, printer: &mut Printer, id: FieldId) {
    let options = context.pool[id].settings.options.as_ref();
    write_deprecation(printer, options.and_then(|options| options.deprecated));
    printer.print(&[], " */\n");
}

/// Tells which class has the constants for an enum field.
fn enum_hint(context: Context, id: FieldId) -> String {
    let class = context.pool[id].enum_type;
    let class = class.map(|id| enum_class_name(context, id));
    class.map_or(String::new(), |class| {
        format!(" one of the values in {{@see \\{class}}}")
    })
}

pub(crate) fn write_property_comment(context: Context, printer: &mut Printer, id: FieldId) {
    printer.print(&[], "/**\n");
    write_field_line(context, printer, id);
    write_field_end(context, printer, id);
}

pub(crate) fn write_getter_comment(context: Context, printer: &mut Printer, id: FieldId) {
    let field = &context.pool[id];
    let can_be_null = field.has_presence() && field.message_type.is_some();
    let variables = [
        ("type", documented_getter_type(context, id)),
        ("null", if can_be_null { "|null" } else { "" }.to_string()),
        ("hint", enum_hint(context, id)),
    ];
    let variables = variables
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    printer.print(&[], "/**\n");
    write_field_line(context, printer, id);
    printer.print(&variables, " * @return ^type^^null^^hint^\n");
    write_field_end(context, printer, id);
}

pub(crate) fn write_setter_comment(context: Context, printer: &mut Printer, id: FieldId) {
    printer.print(&[], "/**\n");
    write_field_line(context, printer, id);
    printer.print(
        &[
            ("type", &documented_setter_type(context, id)),
            ("hint", &enum_hint(context, id)),
        ],
        " * @param ^type^ $var^hint^\n * @return $this\n",
    );
    write_field_end(context, printer, id);
}

/// Comment for the getter of the value in a wrapper message.
pub(crate) fn write_wrapper_getter_comment(
    context: Context,
    printer: &mut Printer,
    id: FieldId,
    value: FieldId,
) {
    printer.print(
        &[("name", &camel_case(&context.pool[id].name))],
        "/**\n * Returns the unboxed value from <code>get^name^()</code>\n\n",
    );
    write_field_line(context, printer, id);
    printer.print(
        &[("type", &documented_getter_type(context, value))],
        " * @return ^type^|null\n */\n",
    );
}

/// Comment for the setter of the value in a wrapper message.
pub(crate) fn write_wrapper_setter_comment(
    context: Context,
    printer: &mut Printer,
    id: FieldId,
    value: FieldId,
) {
    let class = context.pool[value].containing_type;
    let class = class.map(|id| message_class_name(context, id));
    printer.print(
        &[("class", &class.unwrap_or_default())],
        "/**\n * Sets the field by wrapping a primitive type in a ^class^ object.\n\n",
    );
    write_field_line(context, printer, id);
    printer.print(
        &[("type", &documented_setter_type(context, value))],
        " * @param ^type^|null $var\n * @return $this\n */\n",
    );
}

pub(crate) fn write_enum_comment(context: Context, printer: &mut Printer, id: EnumId) {
    let node = &context.pool[id];
    let options = node.settings.options.as_ref();
    printer.print(&[], "/**\n");
    write_deprecation(printer, options.and_then(|options| options.deprecated));
    write_source_comment(context, printer, Element::Enum(id));
    printer.print(
        &[("name", &node.full_name)],
        " * Protobuf type <code>^name^</code>\n */\n",
    );
}

pub(crate) fn write_enum_value_comment(context: Context, printer: &mut Printer, id: EnumValueId) {
    printer.print(&[], "/**\n");
    write_source_comment(context, printer, Element::EnumValue(id));
    printer.print(
        &[("line", &escape(&enum_value_line(context.pool, id)))],
        " * Generated from protobuf enum <code>^line^</code>\n */\n",
    );
}

#[cfg(test)]
mod tests {
    use super::escape;

    #[test]
    fn ends_of_comments_and_tags_are_escaped() {
        // Arrange
        let text = "/* a */ **/ @b {@*} x";

        // Act
        let escaped = escape(text);

        // Assert
        assert_eq!(escaped, "/* a {@*} *{@*} \\@b {\\@*} x");
    }
}
