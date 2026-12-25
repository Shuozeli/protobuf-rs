//! The description of a message that the lite runtime uses instead of
//! generated methods. It is a string of numbers and an array of objects.

use crate::generator::Printer;
use crate::schema::{Edition, FieldType};

use super::message::MessageGenerator;
use crate::languages::java::bit_fields::{bit_field_count, bit_field_name};
use crate::languages::java::field_info::FieldInfo;
use crate::languages::java::java_type::JavaType;
use crate::languages::java::template::Template;

const IS_PROTO2: u32 = 0x1;
const IS_MESSAGE_SET: u32 = 0x2;
const HAS_EDITION: u32 = 0x4;

/// Type of a map field.
const MAP: u32 = 50;
/// Difference between the types of fields in and outside of oneofs.
const IN_ONEOF: u32 = 51;

/// Bits that are added to the type of a field.
const REQUIRED: u32 = 0x100;
const CHECKS_UTF8: u32 = 0x200;
const NEEDS_INITIALIZATION_CHECK: u32 = 0x400;
const CLOSED_ENUM: u32 = 0x800;
const HAS_HASBIT: u32 = 0x1000;

/// Length from which on a line of the string ends.
const LINE_LENGTH: usize = 80;

/// UTF-16 characters that contain numbers.
#[derive(Default)]
struct Info(Vec<u16>);

impl Info {
    /// Adds a number. Large ones take several characters, which are never
    /// surrogates.
    fn push(&mut self, number: u32) {
        let mut rest = number;
        while rest >= 0xd800 {
            self.0.push(0xe000 | (rest & 0x1fff) as u16);
            rest >>= 13;
        }
        self.0.push(rest as u16);
    }

    fn push_count(&mut self, count: usize) {
        self.push(count as u32);
    }

    fn write(&self, p: &mut Printer) {
        let mut line = String::new();
        p.write("java.lang.String info =\n");
        for code in &self.0 {
            line.push_str(&escape(*code));
            if line.len() >= LINE_LENGTH {
                p.write_with(&[("line", &line)], "    \"$line$\" +\n");
                line.clear();
            }
        }
        p.write_with(&[("line", &line)], "    \"$line$\";\n");
    }
}

fn escape(code: u16) -> String {
    match u8::try_from(code) {
        Ok(b'\t') => "\\t".to_string(),
        Ok(0x08) => "\\b".to_string(),
        Ok(b'\n') => "\\n".to_string(),
        Ok(b'\r') => "\\r".to_string(),
        Ok(0x0c) => "\\f".to_string(),
        Ok(c @ (b'\'' | b'"' | b'\\')) => format!("\\{}", char::from(c)),
        Ok(c @ 0x20..=0x7f) => char::from(c).to_string(),
        _ => format!("\\u{code:04x}"),
    }
}

/// The type numbers of the lite runtime have another order than those of
/// descriptors.
fn type_number(f: &FieldInfo) -> u32 {
    let kind = f.field.kind() as u32;
    let is_group = f.field.kind() == FieldType::Group;
    if f.context.pool.is_map(f.id) {
        return MAP;
    }
    if f.field.is_packed() {
        // Strings and messages can not be packed.
        return if kind < FieldType::String as u32 {
            kind + 34
        } else {
            kind + 30
        };
    }
    let singular = match kind {
        _ if is_group => 17,
        _ if kind < FieldType::Group as u32 => kind - 1,
        _ => kind - 2,
    };
    if f.field.is_repeated() {
        return if is_group { 49 } else { singular + 18 };
    }
    if f.context.real_oneof(f.id).is_some() {
        return singular + IN_ONEOF;
    }
    singular
}

fn has_closed_enum(f: &FieldInfo) -> bool {
    if f.context.pool.is_map(f.id) {
        return f.map_value_type() == JavaType::Enum && !f.map_has_unknown_enum_values();
    }
    f.java_type() == JavaType::Enum && !f.has_unknown_enum_values()
}

/// Whether a message with the field may lack a required field.
fn needs_initialization_check(f: &FieldInfo) -> bool {
    let message = f.field.message_type;
    f.field.is_required() || message.is_some_and(|id| f.context.has_required_fields(id))
}

fn write_field(f: &FieldInfo, info: &mut Info, p: &mut Printer) {
    let is_map = f.context.pool.is_map(f.id);
    let bits = [
        (REQUIRED, f.field.is_required()),
        (CHECKS_UTF8, f.checks_utf8()),
        (NEEDS_INITIALIZATION_CHECK, needs_initialization_check(f)),
        (CLOSED_ENUM, has_closed_enum(f)),
        (HAS_HASBIT, f.has_hasbit()),
    ];
    let bits = bits.iter().filter(|(_, is_set)| *is_set);
    let bits: u32 = bits.map(|(bit, _)| bit).sum();
    info.push(f.field.number as u32);
    info.push(type_number(f) | bits);
    let is_message = f.java_type() == JavaType::Message;
    if let Some(oneof) = f.context.real_oneof(f.id) {
        info.push_count(f.context.pool[oneof].index);
        if is_message {
            p.write("$type$.class,\n");
        }
    } else {
        if f.has_hasbit() {
            info.push_count(f.bit);
        }
        p.write("\"$name$_\",\n");
        if is_message && !is_map && f.field.is_repeated() {
            p.write("$type$.class,\n");
        }
    }
    if is_map {
        p.write(
            r"
                com.google.protobuf.MapEntryLite
                .<$type_parameters$>newDefaultInstance(
                    $key_wire_type$,
                    $key_default_value$,
                    $value_wire_type$,
                    $value_default_value$),
            ",
        );
    }
    if has_closed_enum(f) {
        if is_map {
            p.write("$value_enum_type$.internalGetVerifier(),\n");
        } else {
            p.write("$type$.internalGetVerifier(),\n");
        }
    }
}

/// Writes the statements that create the description.
pub fn write(message: &MessageGenerator, p: &mut Printer) {
    let cx = message.context;
    let mut info = Info::default();
    let mut flags = 0;
    if cx.pool.is_message_set(message.id) {
        flags |= IS_MESSAGE_SET;
    }
    let edition = cx.pool[cx.file].edition;
    if !cx.options.strip_nonfunctional_codegen {
        if edition == Edition::PROTO2 {
            flags |= IS_PROTO2;
        } else if edition != Edition::PROTO3 {
            flags |= HAS_EDITION;
        }
    }
    info.push(flags);
    info.push_count(message.fields.len());
    if message.fields.is_empty() {
        p.write("java.lang.Object[] objects = null;\n");
    } else {
        p.write("java.lang.Object[] objects = new java.lang.Object[] {\n");
        p.with_indent(|p| write_fields(message, &mut info, p));
        p.write("};\n");
    }
    info.write(p);
    p.write("return newMessageInfo(DEFAULT_INSTANCE, info, objects);\n");
}

fn write_fields(message: &MessageGenerator, info: &mut Info, p: &mut Printer) {
    let cx = message.context;
    info.push_count(message.oneofs.len());
    for oneof in &message.oneofs {
        let name = &cx.oneof_names(*oneof).name;
        p.write_with(&[("name", name)], "\"$name$_\",\n\"$name$Case_\",\n");
    }
    let bit_fields = bit_field_count(message.bit_count);
    for i in 0..bit_fields {
        p.write_with(&[("name", &bit_field_name(i))], "\"$name$\",\n");
    }
    info.push_count(bit_fields);
    let fields = || message.fields.iter().map(|field| &field.info);
    let numbers = || fields().map(|f| f.field.number as u32);
    info.push(numbers().min().unwrap_or(0));
    info.push(numbers().max().unwrap_or(0));
    info.push_count(message.fields.len());
    let maps = fields().filter(|f| cx.pool.is_map(f.id)).count();
    let repeated = fields().filter(|f| f.field.is_repeated()).count();
    info.push_count(maps);
    info.push_count(repeated - maps);
    info.push_count(fields().filter(|f| needs_initialization_check(f)).count());
    let mut sorted: Vec<_> = message.fields.iter().collect();
    sorted.sort_by_key(|field| field.info.field.number);
    for field in sorted {
        field.write(p, |_, f, p| write_field(f, info, p));
    }
}
