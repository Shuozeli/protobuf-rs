//! Comments for the generated classes and methods.

use crate::analyzer::names::to_camel_case;
use crate::analyzer::pool::{
    Element, EnumId, EnumValueId, FieldId, FileId, MessageId, MethodId, ServiceId,
};
use crate::generator::{source_location, Printer};

use crate::languages::java::context::Context;
use crate::languages::java::debug_string;
use crate::languages::java::template::Template;

/// Language of the documentation tool.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Style {
    Javadoc,
    Kdoc,
}

/// What a method does with a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Accessor {
    Hazzer,
    Getter,
    Setter,
    Clearer,
    ListCount,
    ListGetter,
    ListIndexedGetter,
    ListIndexedSetter,
    ListAdder,
    ListMultiAdder,
}

/// The form in which a method takes or returns the value of a field.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ValueForm {
    Value,
    /// The number of an enum value.
    EnumNumber,
    /// A string as `ByteString`.
    Bytes,
}

/// The class a method belongs to.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Owner {
    Message,
    /// The method returns the builder.
    Builder,
    /// The method is private and does not mention deprecation.
    Private,
}

/// Replaces what ends a comment or means something in Javadoc.
fn escape_javadoc(text: &str) -> String {
    let mut result = String::with_capacity(text.len() * 2);
    let mut previous = '*';
    for c in text.chars() {
        match c {
            '*' if previous == '/' => result.push_str("&#42;"),
            '/' if previous == '*' => result.push_str("&#47;"),
            '@' => result.push_str("&#64;"),
            '<' => result.push_str("&lt;"),
            '>' => result.push_str("&gt;"),
            '&' => result.push_str("&amp;"),
            '\\' => result.push_str("&#92;"),
            _ => result.push(c),
        }
        previous = c;
    }
    result
}

/// Replaces what begins or ends a comment.
fn escape_kdoc(text: &str) -> String {
    let mut result = String::with_capacity(text.len() * 2);
    let mut previous = 'a';
    for c in text.chars() {
        match c {
            '*' if previous == '/' => result.push_str("&#42;"),
            '/' if previous == '*' => result.push_str("&#47;"),
            _ => result.push(c),
        }
        previous = c;
    }
    result
}

impl Style {
    fn escape(self, text: &str) -> String {
        match self {
            Self::Javadoc => escape_javadoc(text),
            Self::Kdoc => escape_kdoc(text),
        }
    }
}

fn is_c_space(c: char) -> bool {
    c.is_ascii_whitespace() || c == '\x0b'
}

/// Writes the comment of an element in the source.
fn write_source_comment(cx: &Context, file: FileId, path: &[i32], style: Style, p: &mut Printer) {
    let Some(location) = source_location(cx.pool, file, path) else {
        return;
    };
    let mut comments = [&location.leading_comments, &location.trailing_comments].into_iter();
    let comment = comments.find_map(|comment| comment.as_deref().filter(|c| !c.is_empty()));
    let Some(comment) = comment.filter(|_| !cx.options.strip_nonfunctional_codegen) else {
        return;
    };
    let (start, end) = match style {
        Style::Javadoc => (" * <pre>\n", " * </pre>\n *\n"),
        Style::Kdoc => (" * ```\n", " * ```\n *\n"),
    };
    let comment = style.escape(comment);
    let mut lines: Vec<&str> = comment.split('\n').collect();
    while lines.pop_if(|line| line.is_empty()).is_some() {}
    p.write(start);
    for line in lines {
        match line.trim_start_matches(is_c_space) {
            "" => p.write(" *\n"),
            line => p.write_with(&[("line", line)], " * $line$\n"),
        }
    }
    p.write(end);
}

fn write_declaration(cx: &Context, id: FieldId, style: Style, p: &mut Printer) {
    let line = if cx.options.strip_nonfunctional_codegen {
        cx.pool[id].name.clone()
    } else {
        debug_string::field_line(cx.pool, id)
    };
    let template = match style {
        Style::Javadoc => " * <code>$def$</code>\n",
        Style::Kdoc => " * `$def$`\n",
    };
    p.write_with(&[("def", &style.escape(&line))], template);
}

/// Writes the comment of a message, enum or service.
fn write_type(cx: &Context, element: Element, style: Style, p: &mut Printer) {
    let pool = cx.pool;
    let (kind, file, full_name) = match element {
        Element::Message(id) => ("type", pool[id].file, &pool[id].full_name),
        Element::Enum(id) => ("enum", pool[id].file, &pool[id].full_name),
        Element::Service(id) => ("service", pool[id].file, &pool[id].full_name),
        _ => return,
    };
    p.write("/**\n");
    write_source_comment(cx, file, &pool.path_of(element), style, p);
    let template = match style {
        Style::Javadoc => " * Protobuf $kind$ {@code $full_name$}\n */\n",
        Style::Kdoc => " * Protobuf $kind$ `$full_name$`\n */\n",
    };
    let full_name = style.escape(full_name);
    p.write_with(&[("kind", kind), ("full_name", &full_name)], template);
}

pub fn write_message(cx: &Context, id: MessageId, style: Style, p: &mut Printer) {
    write_type(cx, Element::Message(id), style, p);
}

pub fn write_enum(cx: &Context, id: EnumId, p: &mut Printer) {
    write_type(cx, Element::Enum(id), Style::Javadoc, p);
}

pub fn write_service(cx: &Context, id: ServiceId, p: &mut Printer) {
    write_type(cx, Element::Service(id), Style::Javadoc, p);
}

pub fn write_enum_value(cx: &Context, id: EnumValueId, p: &mut Printer) {
    let value = &cx.pool[id];
    let file = cx.pool[value.parent].file;
    p.write("/**\n");
    write_source_comment(cx, file, &value.path, Style::Javadoc, p);
    if !cx.options.strip_nonfunctional_codegen {
        let line = escape_javadoc(&debug_string::enum_value_line(cx.pool, id));
        p.write_with(&[("def", &line)], " * <code>$def$</code>\n */\n");
    }
}

pub fn write_method(cx: &Context, id: MethodId, p: &mut Printer) {
    let method = &cx.pool[id];
    let file = cx.pool[method.service].file;
    p.write("/**\n");
    write_source_comment(cx, file, &method.path, Style::Javadoc, p);
    let line = escape_javadoc(&debug_string::method_line(cx.pool, id));
    p.write_with(&[("def", &line)], " * <code>$def$</code>\n */\n");
}

fn write_field_start(cx: &Context, id: FieldId, style: Style, p: &mut Printer) {
    let field = &cx.pool[id];
    p.write("/**\n");
    write_source_comment(cx, field.file, &field.path, style, p);
    write_declaration(cx, id, style, p);
}

/// Writes a comment with the declaration of a field.
pub fn write_field(cx: &Context, id: FieldId, style: Style, p: &mut Printer) {
    write_field_start(cx, id, style, p);
    p.write(" */\n");
}

fn write_deprecation(cx: &Context, id: FieldId, p: &mut Printer) {
    let field = &cx.pool[id];
    let options = field.settings.options.as_ref();
    if options.and_then(|options| options.deprecated) != Some(true) {
        return;
    }
    p.write_with(
        &[("name", &field.full_name)],
        " * @deprecated $name$ is deprecated.\n",
    );
    if cx.options.strip_nonfunctional_codegen {
        return;
    }
    let location = source_location(cx.pool, field.file, &field.path);
    let line = location.and_then(|location| location.span.first());
    let line = line.copied().unwrap_or(0).to_string();
    p.write_with(
        &[("file", &cx.pool[field.file].name), ("line", &line)],
        " *     See $file$;l=$line$\n",
    );
}

/// The tags for the parameters and the result of an accessor.
fn accessor_tags(accessor: Accessor, form: ValueForm) -> &'static str {
    match (form, accessor) {
        (ValueForm::Value, Accessor::Hazzer) => " * @return Whether the $name$ field is set.\n",
        (ValueForm::Value, Accessor::Getter) => " * @return The $name$.\n",
        (ValueForm::Value, Accessor::Setter) => " * @param value The $name$ to set.\n",
        (ValueForm::Value, Accessor::ListCount) => " * @return The count of $name$.\n",
        (ValueForm::Value, Accessor::ListGetter) => " * @return A list containing the $name$.\n",
        (ValueForm::Value, Accessor::ListIndexedGetter) => {
            r"
                 * @param index The index of the element to return.
                 * @return The $name$ at the given index.
            "
        }
        (ValueForm::Value, Accessor::ListIndexedSetter) => {
            r"
                 * @param index The index to set the value at.
                 * @param value The $name$ to set.
            "
        }
        (ValueForm::Value, Accessor::ListAdder) => " * @param value The $name$ to add.\n",
        (ValueForm::Value, Accessor::ListMultiAdder) => " * @param values The $name$ to add.\n",
        (ValueForm::EnumNumber, Accessor::Getter) => {
            " * @return The enum numeric value on the wire for $name$.\n"
        }
        (ValueForm::EnumNumber, Accessor::Setter) => {
            " * @param value The enum numeric value on the wire for $name$ to set.\n"
        }
        (ValueForm::EnumNumber, Accessor::ListGetter) => {
            " * @return A list containing the enum numeric values on the wire for $name$.\n"
        }
        (ValueForm::EnumNumber, Accessor::ListIndexedGetter) => {
            r"
                 * @param index The index of the value to return.
                 * @return The enum numeric value on the wire of $name$ at the given index.
            "
        }
        (ValueForm::EnumNumber, Accessor::ListIndexedSetter) => {
            r"
                 * @param index The index to set the value at.
                 * @param value The enum numeric value on the wire for $name$ to set.
            "
        }
        (ValueForm::EnumNumber, Accessor::ListAdder) => {
            " * @param value The enum numeric value on the wire for $name$ to add.\n"
        }
        (ValueForm::EnumNumber, Accessor::ListMultiAdder) => {
            " * @param values The enum numeric values on the wire for $name$ to add.\n"
        }
        (ValueForm::Bytes, Accessor::Getter) => " * @return The bytes for $name$.\n",
        (ValueForm::Bytes, Accessor::Setter) => " * @param value The bytes for $name$ to set.\n",
        (ValueForm::Bytes, Accessor::ListGetter) => {
            " * @return A list containing the bytes for $name$.\n"
        }
        (ValueForm::Bytes, Accessor::ListIndexedGetter) => {
            r"
                 * @param index The index of the value to return.
                 * @return The bytes of the $name$ at the given index.
            "
        }
        (ValueForm::Bytes, Accessor::ListIndexedSetter) => {
            r"
                 * @param index The index to set the value at.
                 * @param value The bytes of the $name$ to set.
            "
        }
        (ValueForm::Bytes, Accessor::ListAdder) => {
            " * @param value The bytes of the $name$ to add.\n"
        }
        (ValueForm::Bytes, Accessor::ListMultiAdder) => {
            " * @param values The bytes of the $name$ to add.\n"
        }
        (_, Accessor::Clearer | Accessor::Hazzer | Accessor::ListCount) => "",
    }
}

/// An accessor in the terms of its documentation.
#[derive(Debug, Clone, Copy)]
pub struct AccessorDoc {
    pub accessor: Accessor,
    pub form: ValueForm,
    pub owner: Owner,
    pub style: Style,
}

/// Writes the comment of a method for a field.
pub fn write_accessor(cx: &Context, id: FieldId, doc: AccessorDoc, p: &mut Printer) {
    let field = &cx.pool[id];
    write_field_start(cx, id, doc.style, p);
    if doc.style == Style::Javadoc && doc.owner != Owner::Private {
        write_deprecation(cx, id, p);
    }
    let name = to_camel_case(&field.name, true);
    p.write_with(&[("name", &name)], accessor_tags(doc.accessor, doc.form));
    let takes_enum = doc.form == ValueForm::Value
        && matches!(
            doc.accessor,
            Accessor::Setter | Accessor::ListIndexedSetter | Accessor::ListMultiAdder
        );
    let is_open_enum = field.enum_type.is_some_and(|id| !cx.pool[id].is_closed());
    if takes_enum && is_open_enum {
        p.write(" * @throws IllegalArgumentException if UNRECOGNIZED is provided.\n");
    }
    if doc.owner == Owner::Builder {
        p.write(" * @return This builder for chaining.\n");
    }
    p.write(" */\n");
}
