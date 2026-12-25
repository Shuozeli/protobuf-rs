//! Variables for map fields.

use crate::analyzer::pool::FieldId;

use crate::languages::java::context::Context;
use crate::languages::java::default_value::default_value;
use crate::languages::java::field_info::{type_name, FieldInfo};
use crate::languages::java::java_type::{wire_type_constant, JavaType};

fn wire_type(cx: &Context, id: FieldId) -> String {
    let constant = wire_type_constant(cx.pool[id].kind());
    format!("com.google.protobuf.WireFormat.FieldType.{constant}")
}

/// The type of a parameter that may be null.
fn nullable(type_name: &str) -> String {
    format!("/* nullable */\n{type_name}")
}

/// Adds the variables for the types of keys and values.
pub fn add_map_variables(f: &mut FieldInfo) {
    let cx = f.context;
    let (key, value) = f.map_fields();
    let boxed_key_type = type_name(cx, key, true);
    let value_type = f.map_value_type();
    let value_default = default_value(cx.pool, &cx.classes, value);
    let boxed_value_type = if value_type == JavaType::Enum {
        let enum_type = type_name(cx, value, false);
        let unrecognized = if f.map_has_unknown_enum_values() {
            format!("{enum_type}.UNRECOGNIZED")
        } else {
            value_default.clone()
        };
        f.variables.add("value_type", "int");
        f.variables.add("value_type_pass_through_nullness", "int");
        let default = format!("{value_default}.getNumber()");
        f.variables.add("value_default_value", default);
        f.variables.add(
            "value_enum_type_pass_through_nullness",
            nullable(&enum_type),
        );
        f.variables.add("value_enum_type", enum_type);
        f.variables.add("unrecognized_value", unrecognized);
        "java.lang.Integer".to_string()
    } else {
        let name = type_name(cx, value, false);
        let type_or_null = if value_type.is_reference() {
            nullable(&name)
        } else {
            name.clone()
        };
        f.variables
            .add("value_type_pass_through_nullness", type_or_null);
        f.variables.add("value_type", name);
        f.variables.add("value_default_value", value_default);
        type_name(cx, value, true)
    };
    let variables = &mut f.variables;
    variables.add("key_type", type_name(cx, key, false));
    variables.add("key_wire_type", wire_type(cx, key));
    variables.add(
        "key_default_value",
        default_value(cx.pool, &cx.classes, key),
    );
    variables.add("value_wire_type", wire_type(cx, value));
    variables.add(
        "type_parameters",
        format!("{boxed_key_type}, {boxed_value_type}"),
    );
    variables.add("boxed_key_type", boxed_key_type);
    variables.add("boxed_value_type", boxed_value_type);
}
