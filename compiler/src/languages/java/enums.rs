//! What enums of both runtimes have in common.

use crate::analyzer::pool::{Enum, EnumId, EnumValue, EnumValueId};
use crate::generator::Printer;

use crate::languages::java::context::Context;
use crate::languages::java::doc_comment::write_enum_value;
use crate::languages::java::template::Template;

/// An enum whose values are sorted into those with their own Java constant
/// and aliases of these.
pub struct JavaEnum<'a> {
    pub node: &'a Enum,
    /// The first value for every number, with its index.
    pub canonical: Vec<(usize, EnumValueId)>,
    /// Other values, with the one they stand for.
    aliases: Vec<(EnumValueId, EnumValueId)>,
}

pub fn is_deprecated(value: &EnumValue) -> bool {
    let options = value.settings.options.as_ref();
    options.is_some_and(|options| options.deprecated == Some(true))
}

/// Prefix for the declaration of the enum.
pub fn deprecation(node: &Enum) -> &'static str {
    let options = node.settings.options.as_ref();
    Context::deprecation(options.and_then(|options| options.deprecated))
}

impl<'a> JavaEnum<'a> {
    pub fn new(cx: &'a Context<'a>, id: EnumId) -> Self {
        let node = &cx.pool[id];
        let mut canonical = Vec::new();
        let mut aliases = Vec::new();
        for (index, value) in node.values.iter().enumerate() {
            let number = cx.pool[*value].number;
            match cx.pool.find_enum_value_by_number(id, number) {
                Some(first) if first != *value => aliases.push((*value, first)),
                _ => canonical.push((index, *value)),
            }
        }
        Self {
            node,
            canonical,
            aliases,
        }
    }

    pub fn has_aliases(&self) -> bool {
        !self.aliases.is_empty()
    }

    /// Writes the constants for aliases and for the numbers of all values.
    pub fn write_constants(&self, cx: &Context, p: &mut Printer) {
        for (alias, canonical) in &self.aliases {
            write_enum_value(cx, *alias, p);
            p.write_with(
                &[
                    ("classname", &self.node.name),
                    ("name", &cx.pool[*alias].name),
                    ("canonical_name", &cx.pool[*canonical].name),
                ],
                "public static final $classname$ $name$ = $canonical_name$;\n",
            );
        }
        for id in &self.node.values {
            let value = &cx.pool[*id];
            write_enum_value(cx, *id, p);
            p.write_with(
                &[
                    (
                        "deprecation",
                        Context::deprecation(Some(is_deprecated(value))),
                    ),
                    ("name", &value.name),
                    ("number", &value.number.to_string()),
                ],
                "$deprecation$public static final int $name$_VALUE = $number$;\n",
            );
        }
        p.write("\n");
    }

    /// Writes the cases of `forNumber`.
    pub fn write_cases(&self, cx: &Context, p: &mut Printer) {
        for (_, id) in &self.canonical {
            let value = &cx.pool[*id];
            p.write_with(
                &[("name", &value.name), ("number", &value.number.to_string())],
                "case $number$: return $name$;\n",
            );
        }
    }
}
