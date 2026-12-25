//! Classes for enums.

use crate::analyzer::pool::EnumId;
use crate::generator::Output;
use crate::languages::php::doc_comment::{write_enum_comment, write_enum_value_comment};
use crate::languages::php::metadata::write_head;
use crate::languages::php::names::{
    class_file_name, constant_name, enum_class_name, split_class_name,
};
use crate::languages::php::{new_printer, Context};

const NAME_FUNCTION: &str = r#"];

public static function name($value)
{
    if (!isset(self::$valueToName[$value])) {
        throw new UnexpectedValueException(sprintf(
                'Enum %s has no name defined for value %s', __CLASS__, $value));
    }
    return self::$valueToName[$value];
}


"#;

const VALUE_FUNCTION: &str = r#"public static function value($name)
{
    $const = __CLASS__ . '::' . strtoupper($name);
    if (!defined($const)) {
        throw new UnexpectedValueException(sprintf(
                'Enum %s has no value defined for name %s', __CLASS__, $name));
    }
    return constant($const);
}
"#;

/// Also finds constants with a prefix.
const VALUE_FUNCTION_WITH_RESERVED_NAMES: &str = r#"public static function value($name)
{
    $const = __CLASS__ . '::' . strtoupper($name);
    if (!defined($const)) {
        $pbconst =  __CLASS__. '::PB' . strtoupper($name);
        if (!defined($pbconst)) {
            throw new UnexpectedValueException(sprintf(
                    'Enum %s has no value defined for name %s', __CLASS__, $name));
        }
        return constant($pbconst);
    }
    return constant($const);
}
"#;

/// Adds the file with the class for an enum.
pub(crate) fn generate(context: Context, id: EnumId, output: &mut Output) -> Result<(), String> {
    let pool = context.pool;
    let node = &pool[id];
    if !context.options.is_internal && node.is_closed() {
        return Err(format!(
            "Can't generate PHP code for closed enum {}.  Please use either proto3 or editions \
             without `enum_type = CLOSED`.\n",
            node.full_name
        ));
    }
    let class = enum_class_name(context, id);
    let (namespace, name) = split_class_name(&class);
    let mut printer = new_printer();
    write_head(context, &mut printer);
    if let Some(namespace) = namespace {
        printer.print(
            &[("name", namespace)],
            "namespace ^name^;\n\nuse UnexpectedValueException;\n\n",
        );
    }
    write_enum_comment(context, &mut printer, id);
    printer.print(&[("name", name)], "class ^name^\n{\n");
    printer.indent();
    let mut has_reserved_names = false;
    for id in &node.values {
        let value = &pool[*id];
        let constant = constant_name(&value.name);
        has_reserved_names |= constant != value.name;
        write_enum_value_comment(context, &mut printer, *id);
        printer.print(
            &[("name", &constant), ("number", &value.number.to_string())],
            "const ^name^ = ^number^;\n",
        );
    }
    printer.print(&[], "\nprivate static $valueToName = [\n");
    for id in &node.values {
        let name = &pool[*id].name;
        printer.print(
            &[("constant", &constant_name(name)), ("name", name)],
            "    self::^constant^ => '^name^',\n",
        );
    }
    printer.print(&[], NAME_FUNCTION);
    printer.print(
        &[],
        match has_reserved_names {
            true => VALUE_FUNCTION_WITH_RESERVED_NAMES,
            false => VALUE_FUNCTION,
        },
    );
    printer.outdent();
    printer.print(&[], "}\n\n");
    output.add(class_file_name(&class), printer.into_string());
    Ok(())
}
