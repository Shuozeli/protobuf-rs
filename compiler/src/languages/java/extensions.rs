//! What extensions of both runtimes have in common.

use crate::analyzer::pool::{FieldId, MessageId};
use crate::generator::Printer;

use crate::languages::java::context::Context;
use crate::languages::java::default_value::default_value;
use crate::languages::java::doc_comment::{write_field, Style};
use crate::languages::java::field_info::type_name;
use crate::languages::java::java_type::wire_type_constant;
use crate::languages::java::names::{extension_name, field_constant_name};
use crate::languages::java::template::Template;
use crate::languages::java::variables::Variables;

/// Name of the class with the constant for an extension.
pub fn scope_class(cx: &Context, id: FieldId) -> String {
    let field = &cx.pool[id];
    match field.extension_scope {
        Some(message) => cx.classes.message(message),
        None => cx.classes.file(field.file),
    }
}

/// Writes the constants for an extension. The template declares the one with
/// its description.
pub fn write_extension(cx: &Context, id: FieldId, template: &str, p: &mut Printer) {
    let field = &cx.pool[id];
    let extended = field.containing_type.map(|id| cx.classes.message(id));
    let singular_type = type_name(cx, id, true);
    let prototype = match field.message_type {
        Some(_) => format!("{singular_type}.getDefaultInstance()"),
        None => "null".to_string(),
    };
    let enum_map = match field.enum_type {
        Some(_) => format!("{singular_type}.internalGetValueMap()"),
        None => "null".to_string(),
    };
    let field_type = if field.is_repeated() {
        format!("java.util.List<{singular_type}>")
    } else {
        singular_type.clone()
    };
    let mut variables = Variables::default();
    variables.add("scope", scope_class(cx, id));
    variables.add("name", extension_name(cx.pool, id));
    variables.add("containing_type", extended.unwrap_or_default());
    variables.add("number", field.number.to_string());
    variables.add("constant_name", field_constant_name(&field.name));
    variables.add("index", field.index.to_string());
    variables.add("default", default_value(cx.pool, &cx.classes, id));
    variables.add("type_constant", wire_type_constant(field.kind()));
    variables.add("packed", field.is_packed().to_string());
    variables.add("enum_map", enum_map);
    variables.add("prototype", prototype);
    variables.add("type", field_type);
    variables.add("singular_type", singular_type);
    variables.with(p, |p| {
        p.write("public static final int $constant_name$ = $number$;\n");
        write_field(cx, id, Style::Javadoc, p);
        p.write(template);
    });
}

/// Writes the code that adds an extension to a registry.
pub fn write_registration(cx: &Context, id: FieldId, p: &mut Printer) {
    let scope = scope_class(cx, id);
    let name = extension_name(cx.pool, id);
    p.write_with(
        &[("scope", &scope), ("name", &name)],
        "registry.add($scope$.$name$);\n",
    );
}

/// Adds all extensions declared in a message to a registry.
pub fn write_registrations_in(cx: &Context, id: MessageId, p: &mut Printer) {
    let message = &cx.pool[id];
    for extension in &message.extensions {
        write_registration(cx, *extension, p);
    }
    for nested in &message.nested {
        write_registrations_in(cx, *nested, p);
    }
}
