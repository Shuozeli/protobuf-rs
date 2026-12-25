//! C code for the PHP extension with the classes for the well-known types.

use crate::analyzer::pool::{DescriptorPool, EnumId, FileId, MessageId};
use crate::analyzer::strip_source_retention_options;
use crate::generator::number_format::c_escape;
use crate::generator::{sub, Printer, Sub};
use crate::languages::php::c_templates::*;
use crate::languages::php::names::{
    camel_case, enum_class_name, message_class_name, metadata_class_name, real_oneofs,
};
use crate::languages::php::{Context, Options};
use crate::schema::DescriptorMessage;

const BYTES_PER_LINE: usize = 25;
const ANY: &str = "google.protobuf.Any";
const TIMESTAMP: &str = "google.protobuf.Timestamp";

/// Returns the content of the file.
pub(crate) fn generate(pool: &DescriptorPool, files: &[FileId]) -> String {
    let options = Options::default();
    let mut printer = Printer::new();
    printer.print(&[], FILE_HEAD);
    for file in files {
        printer.print(
            &[("c_name", &file_c_name(pool, *file))],
            "static void $c_name$_AddDescriptor();\n",
        );
    }
    for file in files {
        let context = Context {
            pool,
            file: *file,
            options: &options,
        };
        write_file(context, &mut printer);
    }
    printer.print(&[], "static void WellKnownTypes_ModuleInit() {\n");
    for file in files {
        write_initialization(pool, *file, &mut printer);
    }
    printer.print(&[], "}\n");
    printer.into_string()
}

fn file_c_name(pool: &DescriptorPool, file: FileId) -> String {
    pool[file].name.replace(['.', '/'], "_")
}

fn type_c_name(full_name: &str) -> String {
    full_name.replace('.', "_")
}

/// A class name for a C string.
fn escape_class(class: &str) -> String {
    class.replace('\\', "\\\\")
}

fn write_file(context: Context, printer: &mut Printer) {
    let pool = context.pool;
    let file = &pool[context.file];
    let mut proto = pool.file_proto(context.file);
    strip_source_retention_options(pool, &mut proto);
    let bytes = proto.to_bytes();
    let class = metadata_class_name(pool, context.file, false);
    printer.push_variables(vec![
        sub("filename", &file.name),
        sub("c_name", file_c_name(pool, context.file)),
        sub("metadata_c_name", class.replace('\\', "_")),
        sub("metadata_classname", escape_class(&class)),
        sub("size", bytes.len()),
    ]);
    printer.print(&[], DESCRIPTOR_START);
    for line in bytes.chunks(BYTES_PER_LINE) {
        for byte in line {
            printer.print_raw(&format!("'{}', ", c_escape(&[*byte])));
        }
        printer.print(&[], "\n");
    }
    printer.print(&[], ADD_DESCRIPTOR);
    for dependency in &file.dependencies {
        printer.print(
            &[("dependency", &file_c_name(pool, *dependency))],
            "  $dependency$_AddDescriptor();\n",
        );
    }
    printer.print(&[], METADATA_CLASS);
    printer.pop_variables();
    for id in &file.messages {
        write_message(context, printer, *id);
    }
    for id in &file.enums {
        write_enum(context, printer, *id);
    }
}

/// Variables for the class of a message or an enum.
fn class_variables(context: Context, full_name: &str, class: &str) -> Vec<Sub<'static>> {
    vec![
        sub("c_name", type_c_name(full_name)),
        sub("file_c_name", file_c_name(context.pool, context.file)),
        sub("php_name", escape_class(class)),
    ]
}

fn write_enum(context: Context, printer: &mut Printer, id: EnumId) {
    let node = &context.pool[id];
    let class = enum_class_name(context, id);
    printer.push_variables(class_variables(context, &node.full_name, &class));
    printer.print(&[("name", &node.full_name)], ENUM_CLASS);
    for id in &node.values {
        let value = &context.pool[*id];
        printer.print(
            &[("name", &value.name), ("num", &value.number.to_string())],
            ENUM_VALUE,
        );
    }
    printer.print(&[], "}\n\n");
    printer.pop_variables();
}

fn write_message(context: Context, printer: &mut Printer, id: MessageId) {
    let node = &context.pool[id];
    let class = message_class_name(context, id);
    printer.push_variables(class_variables(context, &node.full_name, &class));
    write_methods(context.pool, printer, id);
    write_method_table(context.pool, printer, id);
    printer.print(&[], MESSAGE_END);
    printer.pop_variables();
    for id in &node.nested {
        write_message(context, printer, *id);
    }
    for id in &node.enums {
        write_enum(context, printer, *id);
    }
}

fn write_methods(pool: &DescriptorPool, printer: &mut Printer, id: MessageId) {
    let node = &pool[id];
    printer.print(&[], MESSAGE_START);
    for id in &node.fields {
        let field = &pool[*id];
        let camel_name = camel_case(&field.name);
        let variables = [("name", field.name.as_str()), ("camel_name", &camel_name)];
        printer.print(&variables, ACCESSORS);
        if field.has_presence() {
            printer.print(&variables, PRESENCE);
        }
    }
    for oneof in real_oneofs(pool, id) {
        let name = &pool[oneof].name;
        printer.print(
            &[("name", name), ("camel_name", &camel_case(name))],
            ONEOF_CASE,
        );
    }
}

/// Writes the list of methods. Some types have methods written by hand.
fn write_method_table(pool: &DescriptorPool, printer: &mut Printer, id: MessageId) {
    let node = &pool[id];
    match node.full_name.as_str() {
        ANY => printer.print(&[], ANY_ARGUMENTS),
        TIMESTAMP => printer.print(&[], TIMESTAMP_ARGUMENTS),
        _ => {}
    }
    printer.print(&[], METHODS_START);
    for id in &node.fields {
        let field = &pool[*id];
        let camel_name = camel_case(&field.name);
        let variables = [("camel_name", camel_name.as_str())];
        printer.print(&variables, ACCESSOR_ENTRIES);
        if field.has_presence() {
            printer.print(&variables, PRESENCE_ENTRY);
        }
    }
    for oneof in real_oneofs(pool, id) {
        let camel_name = camel_case(&pool[oneof].name);
        printer.print(&[("camel_name", &camel_name)], ONEOF_ENTRY);
    }
    match node.full_name.as_str() {
        ANY => printer.print(&[], ANY_ENTRIES),
        TIMESTAMP => printer.print(&[], TIMESTAMP_ENTRIES),
        _ => {}
    }
}

/// Writes the calls that register the classes of a file.
fn write_initialization(pool: &DescriptorPool, file: FileId, printer: &mut Printer) {
    let class = metadata_class_name(pool, file, false);
    let mut names = vec![class.replace('\\', "_")];
    for id in &pool[file].messages {
        add_c_names(pool, *id, &mut names);
    }
    let enums = pool[file].enums.iter();
    names.extend(enums.map(|id| type_c_name(&pool[*id].full_name)));
    for name in names {
        printer.print(&[("name", &name)], "  $name$_ModuleInit();\n");
    }
}

fn add_c_names(pool: &DescriptorPool, id: MessageId, names: &mut Vec<String>) {
    let node = &pool[id];
    names.push(type_c_name(&node.full_name));
    for id in &node.nested {
        add_c_names(pool, *id, names);
    }
    let enums = node.enums.iter();
    names.extend(enums.map(|id| type_c_name(&pool[*id].full_name)));
}
