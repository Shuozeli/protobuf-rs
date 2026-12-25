//! Chooses the templates for a field.

use crate::analyzer::pool::FieldId;
use crate::generator::Printer;
use crate::schema::FieldType;

use super::{enum_field, map_field, message_field, primitive_field, string_field};
use crate::languages::java::bit_fields;
use crate::languages::java::context::Context;
use crate::languages::java::field_info::FieldInfo;
use crate::languages::java::java_type::{wire_method_name, JavaType};
use crate::languages::java::map_types::add_map_variables;
use crate::languages::java::names::static_identifier;

/// Parts of the generated code for one kind of field.
pub trait FieldTemplates {
    /// Methods for the interface of the message and its builder.
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer);

    /// Members of the message class.
    fn members(&self, f: &FieldInfo, p: &mut Printer);

    /// Members of the builder.
    fn builder_members(&self, f: &FieldInfo, p: &mut Printer);

    /// For the constructor of the message.
    fn initialization_code(&self, _: &FieldInfo, _: &mut Printer) {}

    /// For `clear` of the builder.
    fn builder_clear_code(&self, _: &FieldInfo, _: &mut Printer) {}

    /// For `mergeFrom` with another message.
    fn merging_code(&self, f: &FieldInfo, p: &mut Printer);

    /// For `buildPartial`.
    fn building_code(&self, _: &FieldInfo, _: &mut Printer) {}

    /// For `mergeFrom` with encoded data.
    fn builder_parsing_code(&self, f: &FieldInfo, p: &mut Printer);

    /// Like [`Self::builder_parsing_code`], for the packed encoding.
    fn builder_parsing_code_from_packed(&self, _: &FieldInfo, _: &mut Printer) {}

    /// For `writeTo`.
    fn serialization_code(&self, f: &FieldInfo, p: &mut Printer);

    /// For `getSerializedSize`.
    fn serialized_size_code(&self, f: &FieldInfo, p: &mut Printer);

    /// Creates the nested builder early.
    fn field_builder_initialization_code(&self, _: &FieldInfo, _: &mut Printer) {}

    /// For `equals`.
    fn equals_code(&self, f: &FieldInfo, p: &mut Printer);

    /// For `hashCode`.
    fn hash_code(&self, f: &FieldInfo, p: &mut Printer);
}

/// Writes the code for a field.
pub struct FieldGenerator<'a> {
    pub info: FieldInfo<'a>,
    templates: &'static dyn FieldTemplates,
}

fn choose_templates(cx: &Context, id: FieldId) -> &'static dyn FieldTemplates {
    let field = &cx.pool[id];
    let is_in_oneof = cx.real_oneof(id).is_some();
    match JavaType::of(field) {
        JavaType::Message if cx.pool.is_map(id) => &map_field::Map,
        JavaType::Message if field.is_repeated() => &message_field::Repeated,
        JavaType::Message if is_in_oneof => &message_field::InOneof,
        JavaType::Message => &message_field::Singular,
        JavaType::Enum if field.is_repeated() => &enum_field::Repeated,
        JavaType::Enum if is_in_oneof => &enum_field::InOneof,
        JavaType::Enum => &enum_field::Singular,
        JavaType::String if field.is_repeated() => &string_field::Repeated,
        JavaType::String if is_in_oneof => &string_field::InOneof,
        JavaType::String => &string_field::Singular,
        _ if field.is_repeated() => &primitive_field::Repeated,
        _ if is_in_oneof => &primitive_field::InOneof,
        _ => &primitive_field::Singular,
    }
}

const NULL_CHECK: &str = "java.util.Objects.requireNonNull(value);";

impl<'a> FieldGenerator<'a> {
    pub fn new(context: &'a Context<'a>, id: FieldId, bit: usize) -> Self {
        let mut info = FieldInfo::new(context, id, bit);
        info.add_builder_bit_variables();
        if context.pool.is_map(id) {
            add_full_map_variables(&mut info);
        } else {
            let is_present = add_type_variables(&mut info);
            add_presence_variables(&mut info, &is_present);
        }
        Self {
            info,
            templates: choose_templates(context, id),
        }
    }

    /// Runs a function with the templates and variables of the field.
    pub fn write(
        &self,
        p: &mut Printer,
        function: impl FnOnce(&dyn FieldTemplates, &FieldInfo, &mut Printer),
    ) {
        self.info
            .variables
            .with(p, |p| function(self.templates, &self.info, p));
    }
}

/// Adds the variables that depend on the kind of the field. Returns the
/// condition for a field without a bit to be set.
fn add_type_variables(f: &mut FieldInfo) -> String {
    let name = f.name;
    match f.java_type() {
        JavaType::Message => {
            let type_name = f.type_name();
            let is_group = f.field.kind() == FieldType::Group;
            f.variables
                .add("empty_list", format!("emptyList({type_name}.class)"));
            f.variables.add("type", type_name);
            let kind = if is_group { "Group" } else { "Message" };
            f.variables.add("group_or_message", kind);
            format!("{name}_ != null")
        }
        JavaType::Enum => {
            f.add_enum_variables();
            let list = "com.google.protobuf.Internal.IntList";
            f.variables.add("field_list_type", list);
            f.variables.add("empty_list", "emptyIntList()");
            f.variables
                .add("name_make_immutable", format!("{name}_.makeImmutable()"));
            f.variables.add("null_check", NULL_CHECK);
            format!("{name}_ != {}.getNumber()", f.default_value())
        }
        JavaType::String => {
            let default = f.default_value();
            f.variables.add("default_init", format!("= {default}"));
            f.variables.add("type", "java.lang.String");
            f.variables.add("default", default);
            let list = "com.google.protobuf.LazyStringArrayList.emptyList()";
            f.variables.add("empty_list", list);
            f.variables.add("null_check", NULL_CHECK);
            format!("!com.google.protobuf.GeneratedMessage.isStringEmpty({name}_)")
        }
        _ => add_primitive_variables(f),
    }
}

fn add_primitive_variables(f: &mut FieldInfo) -> String {
    let name = f.name;
    let java_type = f.java_type();
    let default = f.default_value();
    let (list_type, empty_list) = match java_type.list_name() {
        Some(list) => (format!("{list}List"), format!("empty{list}List()")),
        None => (
            "ProtobufList<com.google.protobuf.ByteString>".to_string(),
            "emptyList(com.google.protobuf.ByteString.class)".to_string(),
        ),
    };
    let default_init = if f.has_java_default() {
        String::new()
    } else {
        format!("= {default}")
    };
    let is_present = |value: &str| match f.field.kind() {
        FieldType::Bytes => format!("!{value}.isEmpty()"),
        FieldType::Float => format!("java.lang.Float.floatToRawIntBits({value}) != 0"),
        FieldType::Double => format!("java.lang.Double.doubleToRawLongBits({value}) != 0"),
        _ => format!("{value} != {default}"),
    };
    let is_present_here = is_present(&format!("{name}_"));
    let capitalized_name = &f.context.field_names(f.id).capitalized_name;
    let is_present_in_other = if f.has_hasbit() {
        format!("other.has{capitalized_name}()")
    } else {
        is_present(&format!("other.get{capitalized_name}()"))
    };
    let null_check = if java_type.is_reference() {
        NULL_CHECK
    } else {
        ""
    };
    let size = f.fixed_size().unwrap_or(0).to_string();
    let list = java_type.list_name().unwrap_or("");
    let variables = &mut f.variables;
    variables.add("type", java_type.primitive_name());
    variables.add("field_type", java_type.primitive_name());
    variables.add("boxed_type", java_type.boxed_name());
    variables.add("capitalized_type", wire_method_name(f.field.kind()));
    variables.add("fixed_size", size);
    variables.add("null_check", null_check);
    variables.add("default", default);
    variables.add("default_init", default_init);
    variables.add("is_other_field_present", is_present_in_other);
    variables.add(
        "field_list_type",
        format!("com.google.protobuf.Internal.{list_type}"),
    );
    variables.add("empty_list", empty_list);
    variables.add("name_make_immutable", format!("{name}_.makeImmutable()"));
    variables.add("repeated_get", format!("{name}_.get{list}"));
    variables.add("repeated_add", format!("{name}_.add{list}"));
    variables.add("repeated_set", format!("{name}_.set{list}"));
    is_present_here
}

fn add_presence_variables(f: &mut FieldInfo, is_present: &str) {
    if f.has_hasbit() {
        f.variables
            .add("is_field_present", bit_fields::get_bit(f.bit));
        let mut set_bit = bit_fields::set_bit_to_local(f.bit);
        // The other templates end the statement themselves, even if it is empty.
        if f.java_type().is_primitive() {
            set_bit.push(';');
        }
        f.variables.add("set_has_field_bit_to_local", set_bit);
    } else {
        f.variables.add("is_field_present", is_present);
        f.variables.add("set_has_field_bit_to_local", "");
    }
}

fn add_full_map_variables(f: &mut FieldInfo) {
    let cx = f.context;
    add_map_variables(f);
    let (key, value) = f.map_fields();
    let key_type = JavaType::of(&cx.pool[key]);
    let key_check = if key_type.is_reference() {
        "java.util.Objects.requireNonNull(key, \"map key\");"
    } else {
        ""
    };
    let value_type = f.map_value_type();
    let value_check = if value_type != JavaType::Enum && value_type.is_reference() {
        "java.util.Objects.requireNonNull(value, \"map value\");"
    } else {
        ""
    };
    let boxed_key = key_type.boxed_name();
    let capitalized_name = &cx.field_names(f.id).capitalized_name;
    let entry = format!("{capitalized_name}DefaultEntryHolder.defaultEntry");
    let entry_type = f.field.message_type.map(|id| &cx.pool[id].full_name);
    let identifier = entry_type.map_or(String::new(), |name| static_identifier(name));
    let descriptor = format!(
        "{}.internal_{identifier}_descriptor, ",
        cx.classes.file(f.field.file)
    );
    let variables = &mut f.variables;
    variables.add("key_null_check", key_check);
    variables.add("value_null_check", value_check);
    variables.add(
        "short_key_type",
        boxed_key.rsplit('.').next().unwrap_or(boxed_key),
    );
    variables.add("default_entry", &entry);
    variables.add("map_field_parameter", entry);
    variables.add("descriptor", descriptor);
    if let Some(message) = cx.pool[value].message_type {
        let class = cx.classes.message(message);
        variables.add("value_interface_type", format!("{class}OrBuilder"));
        variables.add("value_builder_type", format!("{class}.Builder"));
        variables.add(
            "builder_type_parameters",
            format!("{boxed_key}, {class}OrBuilder, {class}, {class}.Builder"),
        );
    }
}
