//! Enums.

use crate::analyzer::pool::{Element, EnumId};
use crate::generator::Printer;
use crate::languages::csharp::doc_comment::write_doc_comment;
use crate::languages::csharp::names::enum_value_name;
use crate::languages::csharp::{Context, OBSOLETE_ATTRIBUTE};
use std::collections::HashSet;

pub(crate) fn write_enum(context: Context, printer: &mut Printer, id: EnumId) {
    let pool = context.pool;
    let node = &pool[id];
    write_doc_comment(context, printer, Element::Enum(id));
    let options = node.settings.options.as_ref();
    if options.is_some_and(|options| options.deprecated == Some(true)) {
        printer.print(&[], OBSOLETE_ATTRIBUTE);
    }
    let access_level = context.access_level();
    let variables = [("access_level", access_level), ("name", node.name.as_str())];
    printer.print(&variables, "$access_level$ enum $name$ {\n");
    printer.indent();
    let mut used_names = HashSet::new();
    let mut used_numbers = HashSet::new();
    for id in &node.values {
        let value = &pool[*id];
        write_doc_comment(context, printer, Element::EnumValue(*id));
        let options = value.settings.options.as_ref();
        if options.is_some_and(|options| options.deprecated == Some(true)) {
            printer.print(&[], OBSOLETE_ATTRIBUTE);
        }
        let mut name = enum_value_name(&node.name, &value.name);
        while !used_names.insert(name.clone()) {
            name.push('_');
        }
        let alias = match used_numbers.insert(value.number) {
            true => "",
            false => ", PreferredAlias = false",
        };
        let variables = [
            ("original_name", value.name.as_str()),
            ("alias", alias),
            ("name", &name),
            ("number", &value.number.to_string()),
        ];
        printer.print(
            &variables,
            "[pbr::OriginalName(\"$original_name$\"$alias$)] $name$ = $number$,\n",
        );
    }
    printer.outdent();
    printer.print(&[], "}\n\n");
}
