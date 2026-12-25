//! Builders and extension properties for messages.

use crate::analyzer::pool::{FieldId, Message, MessageId};
use crate::generator::Printer;
use crate::languages::java::context::Context;
use crate::languages::java::doc_comment::{write_message, Style};
use crate::languages::java::java_type::JavaType;
use crate::languages::java::names::{
    escape_kotlin_keywords, kotlin_factory_name, kotlin_property_name,
};
use crate::languages::java::template::Template;
use crate::languages::java::variables::Variables;

use crate::languages::kotlin::dsl::{is_for_jvm, jvm_synthetic, write_jvm_name};
use crate::languages::kotlin::extensions;
use crate::languages::kotlin::field::FieldGenerator;

/// Writes the code for a message.
pub struct MessageGenerator<'a> {
    context: &'a Context<'a>,
    id: MessageId,
    node: &'a Message,
    variables: Variables,
}

impl<'a> MessageGenerator<'a> {
    pub fn new(context: &'a Context<'a>, id: MessageId) -> Self {
        let node = &context.pool[id];
        let classes = &context.classes;
        let mut variables = Variables::default();
        variables.add("message", escape_kotlin_keywords(&classes.message(id)));
        variables.add(
            "message_kt",
            escape_kotlin_keywords(&classes.kotlin_object(id)),
        );
        variables.add("quoted_message_kt", classes.quoted_kotlin_object(id));
        variables.add("factory", kotlin_factory_name(&node.name));
        variables.add("jvm_synthetic", jvm_synthetic(is_for_jvm(context)));
        Self {
            context,
            id,
            node,
            variables,
        }
    }

    /// Messages in this one except for the entries of maps.
    fn nested(&self) -> impl Iterator<Item = MessageGenerator<'a>> + '_ {
        let ids = self.node.nested.iter();
        let ids = ids.filter(|id| !self.context.pool.is_map_entry(**id));
        ids.map(|id| MessageGenerator::new(self.context, *id))
    }

    /// Writes the function that builds a message, and the object with the
    /// DSL.
    pub fn write_members(&self, p: &mut Printer) {
        self.variables.with(p, |p| {
            if is_for_jvm(self.context) {
                p.write("@kotlin.jvm.JvmName(\"-initialize$factory$\")\n");
            }
            p.write(
                r"
                public inline fun $factory$(block: $message_kt$.Dsl.() -> kotlin.Unit): $message$ =
                  $message_kt$.Dsl._create($message$.newBuilder()).apply { block() }._build()
            ",
            );
            write_message(self.context, self.id, Style::Kdoc, p);
            p.write_with(&[("name", &self.node.name)], "public object $name$Kt {\n");
            p.with_indent(|p| {
                self.write_dsl(p);
                for nested in self.nested() {
                    nested.write_members(p);
                }
            });
            p.write("}\n");
        });
    }

    fn write_dsl(&self, p: &mut Printer) {
        p.write(
            r"
            @kotlin.OptIn(com.google.protobuf.kotlin.OnlyForUseByGeneratedProtoCode::class)
            @com.google.protobuf.kotlin.ProtoDslMarker
            public class Dsl private constructor(
              private val _builder: $message$.Builder
            ) {
              public companion object {
                $jvm_synthetic$    @kotlin.PublishedApi
                internal fun _create(builder: $message$.Builder): Dsl = Dsl(builder)
              }

              $jvm_synthetic$  @kotlin.PublishedApi
              internal fun _build(): $message$ = _builder.build()
        ",
        );
        p.with_indent(|p| {
            for id in &self.node.fields {
                p.write("\n");
                FieldGenerator::new(self.context, self.id, *id).write(p);
            }
            self.write_oneofs(p);
            if !self.node.extension_ranges.is_empty() {
                extensions::write(self.context, p);
            }
        });
        p.write("}\n");
    }

    fn write_oneofs(&self, p: &mut Printer) {
        for id in self.context.real_oneofs(self.id) {
            let names = self.context.oneof_names(id);
            let capitalized_name = &names.capitalized_name;
            let getter = if self.context.options.enforce_lite {
                format!("{}Case", kotlin_property_name(&names.name))
            } else {
                format!("get{capitalized_name}Case()")
            };
            let mut variables = Variables::default();
            variables.add("oneof_name", &names.name);
            variables.add("oneof_capitalized_name", capitalized_name);
            variables.add("getter", getter);
            variables.with(p, |p| {
                p.write("public val $oneof_name$Case: $message$.$oneof_capitalized_name$Case\n");
                write_jvm_name(self.context, &format!("get{capitalized_name}Case"), p);
                p.write(
                    r"
                      get() = _builder.$getter$

                    public fun clear$oneof_capitalized_name$() {
                      _builder.clear$oneof_capitalized_name$()
                    }
                ",
                );
            });
        }
    }

    /// Writes the functions that extend the classes for Java.
    pub fn write_top_level_members(&self, p: &mut Printer) {
        self.variables.with(p, |p| {
            if !self.context.options.enforce_lite {
                p.write("@kotlin.jvm.JvmSynthetic\n");
            }
            p.write(r"
                public inline fun $message$.copy(block: $quoted_message_kt$.Dsl.() -> kotlin.Unit): $message$ =
                  $quoted_message_kt$.Dsl._create(this.toBuilder()).apply { block() }._build()

            ");
            for nested in self.nested() {
                nested.write_top_level_members(p);
            }
            for id in &self.node.fields {
                let field = &self.context.pool[*id];
                if field.has_presence() && JavaType::of(field) == JavaType::Message {
                    self.write_or_null(*id, p);
                }
            }
        });
    }

    /// Writes the property that is null if the field is not set.
    fn write_or_null(&self, id: FieldId, p: &mut Printer) {
        let field = &self.context.pool[id];
        let Some(field_type) = field.message_type else {
            return;
        };
        let options = field.settings.options.as_ref();
        let is_deprecated = options.is_some_and(|options| options.deprecated == Some(true));
        let names = self.context.field_names(id);
        let classes = &self.context.classes;
        let property = kotlin_property_name(&names.capitalized_name);
        let mut variables = Variables::default();
        variables.add("type", escape_kotlin_keywords(&classes.message(field_type)));
        variables.add("camelcase_name", &names.name);
        variables.add("capitalized_name", &names.capitalized_name);
        variables.add("name", escape_kotlin_keywords(&property));
        let write = |template: &str, p: &mut Printer| {
            if is_deprecated {
                p.write("@kotlin.Deprecated(message = \"Field $camelcase_name$ is deprecated\")\n");
            }
            p.write(template);
        };
        variables.with(p, |p| {
            if is_for_jvm(self.context) {
                write(
                    r"
                    public val $message$OrBuilder.$camelcase_name$OrNull: $type$?
                      get() = if (has$capitalized_name$()) get$capitalized_name$() else null

                ",
                    p,
                );
                return;
            }
            // Other platforms do not have the interface.
            write(
                r"
                public val $message$.$camelcase_name$OrNull: $type$?
                  get() = if (has$capitalized_name$()) this.$name$ else null

            ",
                p,
            );
            write(
                r"
                public val $message$.Builder.$camelcase_name$OrNull: $type$?
                  get() = if (has$capitalized_name$()) this.$name$ else null

            ",
                p,
            );
        });
    }
}
