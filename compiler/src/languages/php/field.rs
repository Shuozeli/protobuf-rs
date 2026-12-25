//! Properties and methods for the fields of a message.

use crate::analyzer::pool::{DefaultValue, DescriptorPool, Field, FieldId, ValueKind};
use crate::generator::number_format::{c_escape, format_general};
use crate::generator::{sub, Printer};
use crate::languages::php::doc_comment::{
    write_getter_comment, write_property_comment, write_setter_comment,
    write_wrapper_getter_comment, write_wrapper_setter_comment,
};
use crate::languages::php::metadata::type_constant;
use crate::languages::php::names::{camel_case, enum_class_name, message_class_name};
use crate::languages::php::type_names::setter_type;
use crate::languages::php::Context;
use crate::schema::FieldType;

const WRAPPERS_FILE: &str = "google/protobuf/wrappers.proto";

fn is_in_oneof(pool: &DescriptorPool, field: &Field) -> bool {
    let oneof = field.containing_oneof;
    oneof.is_some_and(|oneof| !pool.is_synthetic(oneof))
}

/// Writes the property for a field, unless it is in a oneof.
pub(crate) fn write_property(
    context: Context,
    printer: &mut Printer,
    id: FieldId,
) -> Result<(), String> {
    let field = &context.pool[id];
    if !context.options.is_internal && field.is_required() {
        return Err(format!(
            "Can't generate PHP code for required field {}.\n",
            field.full_name
        ));
    }
    if field.kind() == FieldType::Group {
        return Err(format!(
            "Can't generate PHP code for group field {}.  Use regular message encoding instead.\n",
            field.full_name
        ));
    }
    if field.is_repeated() {
        write_property_comment(context, printer, id);
        printer.print(&[("name", &field.name)], "private $^name^;\n");
    } else if !is_in_oneof(context.pool, field) {
        write_property_comment(context, printer, id);
        printer.print(
            &[("name", &field.name), ("value", initial_value(field))],
            "protected $^name^ = ^value^;\n",
        );
    }
    Ok(())
}

fn initial_value(field: &Field) -> &'static str {
    if field.has_presence() {
        return "null";
    }
    zero_value(field.value_kind())
}

fn zero_value(kind: ValueKind) -> &'static str {
    match kind {
        ValueKind::Int32
        | ValueKind::Int64
        | ValueKind::Uint32
        | ValueKind::Uint64
        | ValueKind::Enum => "0",
        ValueKind::Double | ValueKind::Float => "0.0",
        ValueKind::Bool => "false",
        ValueKind::String => "''",
        ValueKind::Message => "null",
    }
}

fn floating_point(value: f64) -> String {
    match value {
        value if value.is_nan() => "nan".to_string(),
        f64::INFINITY => "inf".to_string(),
        f64::NEG_INFINITY => "-inf".to_string(),
        value => format_general(value, 6),
    }
}

/// What the getter returns if a field with presence is not set.
fn default_value(pool: &DescriptorPool, field: &Field) -> String {
    let is_64_bit = matches!(field.value_kind(), ValueKind::Int64 | ValueKind::Uint64);
    if !field.has_default_value && !is_64_bit {
        return zero_value(field.value_kind()).to_string();
    }
    let compatible =
        |value: &dyn std::fmt::Display| format!("GPBUtil::compatibleInt64({value}, '{value}')");
    match &field.default_value {
        DefaultValue::Int32(value) => value.to_string(),
        DefaultValue::Int64(value) => compatible(value),
        DefaultValue::Uint32(value) => value.to_string(),
        DefaultValue::Uint64(value) => compatible(value),
        DefaultValue::Double(value) => floating_point(*value),
        DefaultValue::Float(value) => floating_point(f64::from(*value)),
        DefaultValue::Bool(value) => value.to_string(),
        DefaultValue::Enum(value) => pool[*value].number.to_string(),
        DefaultValue::String(bytes) => format!("'{}'", c_escape(bytes)),
        DefaultValue::Unset => "null".to_string(),
    }
}

/// The condition under which using a deprecated field causes a warning.
fn is_used(pool: &DescriptorPool, field: &Field) -> String {
    let name = &field.name;
    if field.is_repeated() {
        format!("count($this->{name}) !== 0")
    } else if is_in_oneof(pool, field) {
        format!("$this->hasOneof({})", field.number)
    } else if field.has_presence() {
        format!("isset($this->{name})")
    } else {
        format!("$this->{name} !== {}", zero_value(field.value_kind()))
    }
}

/// The field with the value if the type is from `wrappers.proto`.
fn wrapped_field(pool: &DescriptorPool, field: &Field) -> Result<Option<FieldId>, String> {
    let message = field.message_type.filter(|_| !field.is_repeated());
    let message = message.filter(|id| pool[pool[*id].file].name == WRAPPERS_FILE);
    let Some(message) = message else {
        return Ok(None);
    };
    match pool.find_field_by_name(message, "value") {
        Some(value) => Ok(Some(value)),
        None => Err(format!(
            "The type of field {} has no field called value.\n",
            field.full_name
        )),
    }
}

/// Writes all methods for a field.
pub(crate) fn write_accessors(
    context: Context,
    printer: &mut Printer,
    id: FieldId,
) -> Result<(), String> {
    let pool = context.pool;
    let field = &pool[id];
    let options = field.settings.options.as_ref();
    let mut warning = String::new();
    let mut warning_if_used = String::new();
    if options.is_some_and(|options| options.deprecated == Some(true)) {
        warning = format!(
            "@trigger_error('{} is deprecated.', E_USER_DEPRECATED);\n        ",
            field.name
        );
        let condition = is_used(pool, field);
        warning_if_used = format!("if ({condition}) {{\n            {warning}}}\n        ");
    }
    printer.push_variables(vec![
        sub("name", &field.name),
        sub("camel_name", camel_case(&field.name)),
        sub("number", field.number),
        sub("warning", warning),
        sub("warning_if_used", warning_if_used),
    ]);
    let wrapped = wrapped_field(pool, field)?;
    write_getter_comment(context, printer, id);
    write_getters(context, printer, field);
    if let Some(value) = wrapped {
        write_wrapper_getter_comment(context, printer, id, value);
        printer.print(
            &[],
            r#"public function get^camel_name^Unwrapped()
{
    ^warning_if_used^return $this->readWrapperValue("^name^");
}

"#,
        );
    }
    write_setter_comment(context, printer, id);
    write_setter(context, printer, id);
    if let Some(value) = wrapped {
        write_wrapper_setter_comment(context, printer, id, value);
        printer.print(
            &[],
            r#"public function set^camel_name^Unwrapped($var)
{
    $this->writeWrapperValue("^name^", $var);
    return $this;
}

"#,
        );
    }
    printer.pop_variables();
    Ok(())
}

/// Writes the methods to get, check and clear a field.
fn write_getters(context: Context, printer: &mut Printer, field: &Field) {
    if is_in_oneof(context.pool, field) {
        printer.print(
            &[],
            r#"public function get^camel_name^()
{
    ^warning_if_used^return $this->readOneof(^number^);
}

public function has^camel_name^()
{
    ^warning_if_used^return $this->hasOneof(^number^);
}

"#,
        );
        return;
    }
    if field.has_presence() && field.message_type.is_none() {
        printer.print(
            &[("default_value", &default_value(context.pool, field))],
            r#"public function get^camel_name^()
{
    ^warning_if_used^return isset($this->^name^) ? $this->^name^ : ^default_value^;
}

"#,
        );
    } else {
        printer.print(
            &[],
            r#"public function get^camel_name^()
{
    ^warning_if_used^return $this->^name^;
}

"#,
        );
    }
    if field.has_presence() {
        printer.print(
            &[],
            r#"public function has^camel_name^()
{
    ^warning_if_used^return isset($this->^name^);
}

public function clear^camel_name^()
{
    ^warning^unset($this->^name^);
}

"#,
        );
    }
}

fn write_setter(context: Context, printer: &mut Printer, id: FieldId) {
    let field = &context.pool[id];
    printer.print(
        &[("type", &setter_type(context, id))],
        "public function set^camel_name^(^type^ $var)\n{\n",
    );
    printer.indent();
    if !field.is_repeated() {
        printer.print(&[], "^warning^");
    }
    write_check(context, printer, id);
    if field.is_repeated() && !printer.variable("warning").is_empty() {
        printer.print(&[], "if (count($arr) !== 0) {\n    ^warning^}\n");
    }
    if is_in_oneof(context.pool, field) {
        printer.print(&[], "$this->writeOneof(^number^, $var);\n");
    } else if field.is_repeated() {
        printer.print(&[], "$this->^name^ = $arr;\n");
    } else {
        printer.print(&[], "$this->^name^ = $var;\n");
    }
    printer.print(&[], "\nreturn $this;\n");
    printer.outdent();
    printer.print(&[], "}\n\n");
}

/// The class of a value as another argument.
fn class_argument(context: Context, field: FieldId) -> String {
    let field = &context.pool[field];
    let message = field.message_type.map(|id| message_class_name(context, id));
    let class = message.or(field.enum_type.map(|id| enum_class_name(context, id)));
    class.map_or(String::new(), |class| format!(", \\{class}::class"))
}

/// Checks the type of the parameter of a setter.
fn write_check(context: Context, printer: &mut Printer, id: FieldId) {
    let field = &context.pool[id];
    let entry = field.message_type.filter(|_| context.pool.is_map(id));
    if let Some([key, value]) = entry.map(|entry| context.pool[entry].fields.as_slice()) {
        printer.print(
            &[
                ("key", &type_constant(context, *key)),
                ("value", &type_constant(context, *value)),
                ("class", &class_argument(context, *value)),
            ],
            "$arr = GPBUtil::checkMapField($var, \
             \\Google\\Protobuf\\Internal\\GPBType::^key^, \
             \\Google\\Protobuf\\Internal\\GPBType::^value^^class^);\n",
        );
        return;
    }
    let class = class_argument(context, id);
    if field.is_repeated() {
        printer.print(
            &[("type", &type_constant(context, id)), ("class", &class)],
            "$arr = GPBUtil::checkRepeatedField($var, \
             \\Google\\Protobuf\\Internal\\GPBType::^type^^class^);\n",
        );
        return;
    }
    let method = match field.value_kind() {
        ValueKind::Enum => {
            printer.print(&[("class", &class)], "GPBUtil::checkEnum($var^class^);\n");
            return;
        }
        ValueKind::String => {
            let is_utf8 = (field.kind() == FieldType::String).to_string();
            printer.print(
                &[("utf8", &is_utf8)],
                "GPBUtil::checkString($var, ^utf8^);\n",
            );
            return;
        }
        ValueKind::Int32 => "Int32",
        ValueKind::Uint32 => "Uint32",
        ValueKind::Int64 => "Int64",
        ValueKind::Uint64 => "Uint64",
        ValueKind::Double | ValueKind::Float | ValueKind::Bool | ValueKind::Message => return,
    };
    printer.print(&[("method", method)], "GPBUtil::check^method^($var);\n");
}
