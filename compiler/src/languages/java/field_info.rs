//! What the templates for a field need to know about it.

use crate::analyzer::pool::{DefaultValue, Field, FieldId};
use crate::generator::Printer;

use crate::languages::java::bit_fields;
use crate::languages::java::context::Context;
use crate::languages::java::default_value::{default_enum_value, default_value, is_java_default};
use crate::languages::java::doc_comment::{
    write_accessor, write_field, Accessor, AccessorDoc, Owner, Style, ValueForm,
};
use crate::languages::java::features;
use crate::languages::java::java_type::{fixed_size, tag, tag_size, JavaType};
use crate::languages::java::names::field_constant_name;
use crate::languages::java::template::Template;
use crate::languages::java::variables::Variables;

/// A field of a message together with its names and variables.
pub struct FieldInfo<'a> {
    pub context: &'a Context<'a>,
    pub id: FieldId,
    pub field: &'a Field,
    /// Position of the bit that tells whether the field is set.
    pub bit: usize,
    pub name: &'a str,
    has_unknown_enum_values: bool,
    pub variables: Variables,
}

impl<'a> FieldInfo<'a> {
    /// Sets the variables that all kinds of fields have.
    pub fn new(context: &'a Context<'a>, id: FieldId, bit: usize) -> Self {
        let field = &context.pool[id];
        let names = context.field_names(id);
        let options = field.settings.options.as_ref();
        let is_deprecated = options.and_then(|options| options.deprecated);
        let number = field.number;
        let mut variables = Variables::default();
        variables.add("name", &names.name);
        variables.add("capitalized_name", &names.capitalized_name);
        variables.add("constant_name", field_constant_name(&field.name));
        variables.add("number", number.to_string());
        variables.add("tag", tag(field).to_string());
        variables.add("tag_size", tag_size(field).to_string());
        variables.add("deprecation", Context::deprecation(is_deprecated));
        if let Some(oneof) = context.real_oneof(id) {
            let names = context.oneof_names(oneof);
            let name = &names.name;
            variables.add("oneof_name", name);
            variables.add("oneof_capitalized_name", &names.capitalized_name);
            variables.add("set_oneof_case_message", format!("{name}Case_ = {number}"));
            variables.add("clear_oneof_case_message", format!("{name}Case_ = 0"));
            variables.add("has_oneof_case_message", format!("{name}Case_ == {number}"));
            variables.add(
                "negated_has_oneof_case_message",
                format!("{name}Case_ != {number}"),
            );
        }
        let has_unknown_enum_values = features::supports_unknown_enum_values(context.pool, id);
        Self {
            context,
            id,
            field,
            bit,
            name: &names.name,
            has_unknown_enum_values,
            variables,
        }
    }

    /// Adds the variables for the bit in the builder, which all fields have
    /// except those of the lite runtime.
    pub fn add_builder_bit_variables(&mut self) {
        let variables = &mut self.variables;
        variables.add("on_changed", "onChanged();");
        variables.add("get_has_field_bit", bit_fields::get_bit(self.bit));
        variables.add(
            "get_has_field_bit_from_local",
            bit_fields::get_bit_from_local(self.bit),
        );
        let set_bit = bit_fields::set_bit(self.bit) + ";";
        variables.add("set_has_field_bit", set_bit);
        let clear_bit = bit_fields::clear_bit(self.bit) + ";";
        variables.add("clear_has_field_bit", clear_bit);
    }

    /// Adds the variables for the class and the default value of an enum
    /// field.
    pub fn add_enum_variables(&mut self) {
        let type_name = self.type_name();
        let default = self.default_value();
        let unknown = if self.has_unknown_enum_values {
            format!("{type_name}.UNRECOGNIZED")
        } else {
            default.clone()
        };
        let pool = self.context.pool;
        let number = default_enum_value(pool, self.field).map_or(0, |id| pool[id].number);
        self.variables.add("type", type_name);
        self.variables.add("default", default);
        self.variables.add("default_number", number.to_string());
        self.variables.add("unknown", unknown);
    }

    /// The default value as a Java expression.
    pub fn default_value(&self) -> String {
        default_value(self.context.pool, &self.context.classes, self.id)
    }

    pub fn java_type(&self) -> JavaType {
        JavaType::of(self.field)
    }

    /// Name of the class or primitive type for a value.
    pub fn type_name(&self) -> String {
        type_name(self.context, self.id, false)
    }

    /// Whether a bit in the message tells whether the field is set.
    pub fn has_hasbit(&self) -> bool {
        self.field.has_presence() && self.context.real_oneof(self.id).is_none()
    }

    /// Whether Java initializes a variable to the default value anyway.
    pub fn has_java_default(&self) -> bool {
        is_java_default(self.context.pool, self.id)
    }

    pub fn has_custom_bytes_default(&self) -> bool {
        self.java_type() == JavaType::Bytes
            && matches!(&self.field.default_value, DefaultValue::String(bytes) if !bytes.is_empty())
    }

    pub fn checks_utf8(&self) -> bool {
        features::checks_utf8(self.context.pool, self.id)
    }

    pub fn has_unknown_enum_values(&self) -> bool {
        self.has_unknown_enum_values
    }

    /// Encoded size of a value if it is always the same.
    pub fn fixed_size(&self) -> Option<usize> {
        fixed_size(self.field.kind())
    }

    /// The fields for the key and the value of a map.
    ///
    /// # Panics
    ///
    /// If the field is not a map.
    pub fn map_fields(&self) -> (FieldId, FieldId) {
        let entry = self.field.message_type.map(|id| &self.context.pool[id]);
        match entry.map(|entry| entry.fields.as_slice()) {
            Some([key, value]) => (*key, *value),
            _ => panic!("{} is not a map", self.field.full_name),
        }
    }

    pub fn map_value_type(&self) -> JavaType {
        JavaType::of(&self.context.pool[self.map_fields().1])
    }

    pub fn map_has_unknown_enum_values(&self) -> bool {
        features::supports_unknown_enum_values(self.context.pool, self.map_fields().1)
    }

    /// Writes a comment with the declaration of the field.
    pub fn doc(&self, p: &mut Printer) {
        write_field(self.context, self.id, Style::Javadoc, p);
    }

    fn write_accessor_doc(
        &self,
        p: &mut Printer,
        form: ValueForm,
        accessor: Accessor,
        owner: Owner,
    ) {
        let doc = AccessorDoc {
            accessor,
            form,
            owner,
            style: Style::Javadoc,
        };
        write_accessor(self.context, self.id, doc, p);
    }

    /// Writes the comment of a method for the value of the field.
    pub fn accessor_doc(&self, p: &mut Printer, accessor: Accessor, owner: Owner) {
        self.write_accessor_doc(p, ValueForm::Value, accessor, owner);
    }

    /// Writes the comment of a method for a string as `ByteString`.
    pub fn bytes_accessor_doc(&self, p: &mut Printer, accessor: Accessor, owner: Owner) {
        self.write_accessor_doc(p, ValueForm::Bytes, accessor, owner);
    }

    /// Writes the comment of a method for the number of an enum value.
    pub fn enum_value_accessor_doc(&self, p: &mut Printer, accessor: Accessor, owner: Owner) {
        self.write_accessor_doc(p, ValueForm::EnumNumber, accessor, owner);
    }
}

/// Name of the Java type for a value of a field. The boxed type is the one
/// that is always a class.
pub fn type_name(cx: &Context, id: FieldId, is_boxed: bool) -> String {
    let field = &cx.pool[id];
    let java_type = JavaType::of(field);
    match (field.message_type, field.enum_type) {
        (Some(message), _) => cx.classes.message(message),
        (_, Some(id)) => cx.classes.enumeration(id),
        _ if is_boxed => java_type.boxed_name().to_string(),
        _ => java_type.primitive_name().to_string(),
    }
}

/// Explains in a comment why a field has another name than usual.
pub fn extra_field_info(f: &FieldInfo, p: &mut Printer) {
    if let Some(conflict) = &f.context.field_names(f.id).conflict {
        p.write_with(
            &[("field_name", &f.field.name), ("conflict", conflict)],
            r#"
                // An alternative name is used for field "$field_name$" because:
                //     $conflict$
            "#,
        );
    }
}
