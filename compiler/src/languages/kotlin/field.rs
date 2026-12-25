//! Properties and functions of the DSL for a field.

use crate::analyzer::pool::{FieldId, MessageId};
use crate::generator::Printer;
use crate::languages::java::context::Context;
use crate::languages::java::doc_comment::{
    write_accessor, write_field, Accessor, AccessorDoc, Owner, Style, ValueForm,
};
use crate::languages::java::field_info::{type_name, FieldInfo};
use crate::languages::java::java_type::JavaType;
use crate::languages::java::names::{
    escape_kotlin_keywords, is_kotlin_keyword, kotlin_property_name,
};
use crate::languages::java::template::Template;

use crate::languages::kotlin::dsl::{jvm_synthetic, write_jvm_name};
use crate::languages::kotlin::repeated_field;

/// Writes the code for a field.
pub struct FieldGenerator<'a> {
    pub info: FieldInfo<'a>,
    /// The name with a capital, and an underscore if the name is a keyword.
    pub capitalized_name: String,
}

/// Name of the type of a field, which is not repeated.
fn kotlin_type(cx: &Context, id: FieldId) -> String {
    match JavaType::of(&cx.pool[id]) {
        JavaType::Enum | JavaType::Message => type_name(cx, id, false),
        java_type => java_type.kotlin_name().to_string(),
    }
}

impl<'a> FieldGenerator<'a> {
    pub fn new(context: &'a Context<'a>, message: MessageId, id: FieldId) -> Self {
        let mut info = FieldInfo::new(context, id, 0);
        let names = context.field_names(id);
        let suffix = if is_kotlin_keyword(&names.name) {
            "_"
        } else {
            ""
        };
        let property = kotlin_property_name(&names.capitalized_name);
        let safe_name = escape_kotlin_keywords(&property);
        let capitalized_name = format!("{}{suffix}", names.capitalized_name);
        let options = info.field.settings.options.as_ref();
        let deprecation = if options.is_some_and(|options| options.deprecated == Some(true)) {
            format!(
                "@kotlin.Deprecated(message = \"Field {} is deprecated\") ",
                names.name
            )
        } else {
            String::new()
        };
        let variables = &mut info.variables;
        variables.add("kt_name", format!("{}{suffix}", names.name));
        variables.add("kt_property_name", property);
        variables.add("kt_safe_name", safe_name);
        variables.add("kt_capitalized_name", &capitalized_name);
        variables.add("kt_deprecation", deprecation);
        variables.add("message_name", &context.pool[message].name);
        let is_for_jvm = !context.options.is_multiplatform_dsl;
        variables.add("jvm_synthetic", jvm_synthetic(is_for_jvm));
        if context.pool.is_map(id) {
            let (key, value) = info.map_fields();
            let variables = &mut info.variables;
            variables.add("kt_key_type", kotlin_type(context, key));
            variables.add("kt_value_type", kotlin_type(context, value));
        } else {
            let kt_type = escape_kotlin_keywords(&kotlin_type(context, id));
            info.variables.add("kt_type", kt_type);
        }
        Self {
            info,
            capitalized_name,
        }
    }

    pub fn write(&self, p: &mut Printer) {
        self.info.variables.with(p, |p| {
            if self.info.context.pool.is_map(self.info.id) {
                repeated_field::write_map(self, p);
            } else if self.info.field.is_repeated() {
                repeated_field::write_list(self, p);
            } else {
                self.write_singular(p);
            }
        });
    }

    pub fn write_doc(&self, p: &mut Printer) {
        write_field(self.info.context, self.info.id, Style::Kdoc, p);
    }

    pub fn write_accessor_doc(&self, accessor: Accessor, p: &mut Printer) {
        let doc = AccessorDoc {
            accessor,
            form: ValueForm::Value,
            owner: Owner::Message,
            style: Style::Kdoc,
        };
        write_accessor(self.info.context, self.info.id, doc, p);
    }

    /// Writes the annotation for a method whose name in Java consists of a
    /// verb, the name of the field and a suffix.
    pub fn write_jvm_name(&self, verb: &str, suffix: &str, p: &mut Printer) {
        let name = format!("{verb}{}{suffix}", self.capitalized_name);
        write_jvm_name(self.info.context, &name, p);
    }

    /// Writes the accessors of a property. The arguments are the code to
    /// read and to write it.
    fn write_property_accessors(&self, suffix: &str, get: &str, set: &str, p: &mut Printer) {
        p.with_indent(|p| {
            self.write_jvm_name("get", suffix, p);
            p.write("  get() = _builder.");
            p.write(get);
            p.write("\n");
            self.write_jvm_name("set", suffix, p);
            p.write("  set(value) {\n  _builder.");
            p.write(set);
            p.write("\n}\n");
        });
    }

    fn write_singular(&self, p: &mut Printer) {
        let java_type = self.info.java_type();
        self.write_doc(p);
        // The property of the builder would be the method of all messages
        // that tells whether they are initialized.
        let hides_method = java_type.is_primitive() && self.info.field.name == "is_initialized";
        if hides_method {
            p.write("// TODO: b/336400327 - remove this hack; we should access properties\n");
        }
        p.write("$kt_deprecation$public var $kt_name$: $kt_type$\n");
        if hides_method {
            self.write_property_accessors(
                "",
                "get$kt_capitalized_name$()",
                "set$kt_capitalized_name$(value)",
                p,
            );
        } else {
            self.write_property_accessors("", "$kt_safe_name$", "$kt_safe_name$ = value", p);
        }
        if java_type == JavaType::Enum && self.info.has_unknown_enum_values() {
            p.write("$kt_deprecation$public var $kt_name$Value: kotlin.Int\n");
            self.write_property_accessors(
                "Value",
                "$kt_property_name$Value",
                "$kt_property_name$Value = value",
                p,
            );
        }
        self.write_accessor_doc(Accessor::Clearer, p);
        p.write(
            r"
                public fun clear$kt_capitalized_name$() {
                  _builder.clear$capitalized_name$()
                }
            ",
        );
        if self.info.field.has_presence() {
            self.write_accessor_doc(Accessor::Hazzer, p);
            p.write(
                r"
                    public fun has$kt_capitalized_name$(): kotlin.Boolean {
                      return _builder.has$capitalized_name$()
                    }
                ",
            );
        }
        if java_type == JavaType::Message && self.info.has_hasbit() {
            p.write(
                r"
                    $kt_deprecation$
                    public val $message_name$Kt.Dsl.$name$OrNull: $kt_type$?
                      get() = _builder.$name$OrNull
                ",
            );
        }
    }
}
