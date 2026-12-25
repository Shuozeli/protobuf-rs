//! Classes for messages.

use crate::analyzer::pool::MessageId;
use crate::generator::Output;
use crate::languages::php::doc_comment::{write_constructor_comment, write_message_comment};
use crate::languages::php::enums;
use crate::languages::php::field::{write_accessors, write_property};
use crate::languages::php::metadata::write_head;
use crate::languages::php::names::{
    camel_case, class_file_name, message_class_name, metadata_class_name, real_oneofs,
    split_class_name,
};
use crate::languages::php::{new_printer, Context};

/// Well-known types have methods that are written by hand.
fn base_class(full_name: &str) -> &'static str {
    match full_name {
        "google.protobuf.Any" => "AnyBase",
        "google.protobuf.Timestamp" => "TimestampBase",
        _ => "Message",
    }
}

/// Adds the files with the classes for a message and the types in it.
pub(crate) fn generate(context: Context, id: MessageId, output: &mut Output) -> Result<(), String> {
    let pool = context.pool;
    if pool.is_map_entry(id) {
        return Ok(());
    }
    let node = &pool[id];
    let class = message_class_name(context, id);
    let (namespace, name) = split_class_name(&class);
    let mut printer = new_printer();
    write_head(context, &mut printer);
    if let Some(namespace) = namespace {
        printer.print(&[("name", namespace)], "namespace ^name^;\n\n");
    }
    printer.print(&[], "use Google\\Protobuf\\Internal\\GPBType;\n");
    if context.options.is_internal {
        printer.print(
            &[],
            r#"use Google\Protobuf\Internal\GPBWire;
use Google\Protobuf\Internal\InputStream;
"#,
        );
    }
    printer.print(
        &[],
        r#"use Google\Protobuf\Internal\GPBUtil;
use Google\Protobuf\RepeatedField;

"#,
    );
    write_message_comment(context, &mut printer, id);
    printer.print(
        &[("name", name), ("base", base_class(&node.full_name))],
        "class ^name^ extends \\Google\\Protobuf\\Internal\\^base^\n{\n",
    );
    printer.indent();
    for id in &node.fields {
        write_property(context, &mut printer, *id)?;
    }
    for oneof in real_oneofs(pool, id) {
        printer.print(&[("name", &pool[oneof].name)], "protected $^name^;\n");
    }
    printer.print(&[], "\n");
    write_constructor_comment(context, &mut printer, id);
    let metadata = metadata_class_name(pool, context.file, context.options.is_internal);
    printer.print(
        &[("metadata", &metadata)],
        r#"public function __construct($data = null)
{
    \^metadata^::initOnce();
    parent::__construct($data);
}

"#,
    );
    for id in &node.fields {
        write_accessors(context, &mut printer, *id)?;
    }
    for oneof in real_oneofs(pool, id) {
        let name = &pool[oneof].name;
        printer.print(
            &[("camel_name", &camel_case(name)), ("name", name)],
            r#"/**
 * @return string
 */
public function get^camel_name^()
{
    return $this->whichOneof("^name^");
}

"#,
        );
    }
    printer.outdent();
    printer.print(&[], "}\n\n");
    output.add(class_file_name(&class), printer.into_string());
    for id in &node.nested {
        generate(context, *id, output)?;
    }
    for id in &node.enums {
        enums::generate(context, *id, output)?;
    }
    Ok(())
}
