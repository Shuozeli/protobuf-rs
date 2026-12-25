//! What oneofs of both runtimes have in common.

use crate::analyzer::pool::OneofId;
use crate::generator::Printer;

use crate::languages::java::context::Context;
use crate::languages::java::template::Template;
use crate::languages::java::variables::Variables;

pub fn oneof_variables(cx: &Context, id: OneofId) -> Variables {
    let names = cx.oneof_names(id);
    let mut variables = Variables::default();
    variables.add("oneof_name", &names.name);
    variables.add("oneof_capitalized_name", &names.capitalized_name);
    variables.add("cap_oneof_name", names.name.to_ascii_uppercase());
    let class = cx.classes.message(cx.pool[id].containing_type);
    variables.add("classname", class);
    variables
}

/// Writes the content of the enum that tells which field of a oneof is set,
/// and the end of the enum. Needs the variables of the oneof.
pub fn write_case_enum(
    cx: &Context,
    id: OneofId,
    value_of_comment: &str,
    get_number: &str,
    p: &mut Printer,
) {
    let fields = cx.pool[id].fields.iter().map(|id| &cx.pool[*id]);
    p.indent();
    for field in fields.clone() {
        let options = field.settings.options.as_ref();
        let is_deprecated = options.and_then(|options| options.deprecated);
        // Constants for the lite runtime are never marked.
        let is_deprecated = is_deprecated.filter(|_| !cx.options.enforce_lite);
        p.write_with(
            &[
                ("deprecation", Context::deprecation(is_deprecated)),
                ("field_name", &field.name.to_ascii_uppercase()),
                ("field_number", &field.number.to_string()),
            ],
            "$deprecation$$field_name$($field_number$),\n",
        );
    }
    p.write(
        r"
            $cap_oneof_name$_NOT_SET(0);
            private final int value;
            private $oneof_capitalized_name$Case(int value) {
              this.value = value;
            }
        ",
    );
    p.write(value_of_comment);
    p.write(
        r"
            @java.lang.Deprecated
            public static $oneof_capitalized_name$Case valueOf(int value) {
              return forNumber(value);
            }

            public static $oneof_capitalized_name$Case forNumber(int value) {
              switch (value) {
        ",
    );
    for field in fields {
        p.write_with(
            &[
                ("field_name", &field.name.to_ascii_uppercase()),
                ("field_number", &field.number.to_string()),
            ],
            "    case $field_number$: return $field_name$;\n",
        );
    }
    p.write(
        r"
                case 0: return $cap_oneof_name$_NOT_SET;
                default: return null;
              }
            }
        ",
    );
    p.write(get_number);
    p.write("  return this.value;\n}\n");
    p.outdent();
    p.write("};\n\n");
}
