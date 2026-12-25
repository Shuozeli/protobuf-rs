//! Messages for the lite runtime.

use crate::analyzer::pool::{Message, MessageId, OneofId};
use crate::generator::Printer;

use super::field::FieldGenerator;
use super::{enums, extension, message_builder, message_info};
use crate::languages::java::bit_fields::{bit_field_count, bit_field_name};
use crate::languages::java::context::Context;
use crate::languages::java::doc_comment::{write_message, Style};
use crate::languages::java::full::message::write_wrapper_method;
use crate::languages::java::headers::write_generated_annotation;
use crate::languages::java::names::field_constant_name;
use crate::languages::java::oneofs::{oneof_variables, write_case_enum};
use crate::languages::java::template::Template;
use crate::languages::java::variables::Variables;

/// Writes the code for a message.
pub struct MessageGenerator<'a> {
    pub context: &'a Context<'a>,
    pub id: MessageId,
    node: &'a Message,
    pub fields: Vec<FieldGenerator<'a>>,
    /// Number of fields with a bit that tells whether they are set.
    pub bit_count: usize,
    pub oneofs: Vec<OneofId>,
    variables: Variables,
}

impl<'a> MessageGenerator<'a> {
    pub fn new(context: &'a Context<'a>, id: MessageId) -> Self {
        let node = &context.pool[id];
        let mut bit_count = 0;
        let mut fields = Vec::new();
        for id in &node.fields {
            let field = FieldGenerator::new(context, *id, bit_count);
            if field.info.has_hasbit() {
                bit_count += 1;
            }
            fields.push(field);
        }
        let options = node.settings.options.as_ref();
        let is_deprecated = options.and_then(|options| options.deprecated);
        let is_own_file = context.classes.message_has_own_file(id);
        let mut variables = Variables::default();
        variables.add("simple_name", &node.name);
        variables.add("classname", context.classes.message(id));
        variables.add("full_name", &node.full_name);
        variables.add("static", if is_own_file { " " } else { " static " });
        variables.add("deprecation", Context::deprecation(is_deprecated));
        Self {
            context,
            id,
            node,
            fields,
            bit_count,
            oneofs: context.real_oneofs(id),
            variables,
        }
    }

    pub fn has_extension_ranges(&self) -> bool {
        !self.node.extension_ranges.is_empty()
    }

    /// Writes the interface that the message and its builder have in common.
    pub fn write_interface(&self, p: &mut Printer) {
        self.variables.with(p, |p| {
            write_generated_annotation(self.context, self.id, p);
            if self.has_extension_ranges() {
                p.write("$deprecation$public interface $simple_name$OrBuilder extends \n");
                p.write(r"
                        // @@protoc_insertion_point(interface_extends:$full_name$)
                         com.google.protobuf.GeneratedMessageLite.
                              ExtendableMessageOrBuilder<
                                  $simple_name$, $simple_name$.Builder> {
                ");
            } else {
                p.write(r"
                    $deprecation$public interface $simple_name$OrBuilder extends
                        // @@protoc_insertion_point(interface_extends:$full_name$)
                        com.google.protobuf.MessageLiteOrBuilder {
                ");
            }
            p.with_indent(|p| {
                for field in &self.fields {
                    p.write("\n");
                    field.write(p, |t, f, p| t.interface_members(f, p));
                }
                self.for_each_oneof(p, |_, p| {
                    p.write("\npublic $classname$.$oneof_capitalized_name$Case get$oneof_capitalized_name$Case();\n");
                });
            });
            p.write("}\n");
        });
    }

    /// Runs a function with the variables of every oneof.
    pub fn for_each_oneof(&self, p: &mut Printer, write: impl Fn(OneofId, &mut Printer)) {
        for id in &self.oneofs {
            oneof_variables(self.context, *id).with(p, |p| write(*id, p));
        }
    }

    /// Writes the class.
    pub fn write_class(&self, p: &mut Printer) {
        self.variables.with(p, |p| {
            write_message(self.context, self.id, Style::Javadoc, p);
            write_generated_annotation(self.context, self.id, p);
            p.write("$deprecation$public $static$final class $simple_name$ extends\n");
            if self.has_extension_ranges() {
                p.write(
                    r"
                        com.google.protobuf.GeneratedMessageLite.ExtendableMessage<
                          $simple_name$, $simple_name$.Builder> implements
                ",
                );
            } else {
                p.write(
                    r"
                        com.google.protobuf.GeneratedMessageLite<
                            $simple_name$, $simple_name$.Builder> implements
                ",
                );
            }
            p.write(
                r"
                    // @@protoc_insertion_point(message_implements:$full_name$)
                    $simple_name$OrBuilder {
            ",
            );
            p.with_indent(|p| self.write_members(p));
            p.write("}\n\n");
        });
    }

    fn write_members(&self, p: &mut Printer) {
        self.write_constructor(p);
        for id in &self.node.enums {
            enums::write(self.context, *id, p);
        }
        for id in &self.node.nested {
            if !self.context.pool.is_map_entry(*id) {
                let nested = MessageGenerator::new(self.context, *id);
                nested.write_interface(p);
                nested.write_class(p);
            }
        }
        for i in 0..bit_field_count(self.bit_count) {
            p.write_with(&[("bits", &bit_field_name(i))], "private int $bits$;\n");
        }
        self.for_each_oneof(p, |id, p| write_oneof(self.context, id, p));
        for field in &self.fields {
            let constant = field_constant_name(&field.info.field.name);
            let number = field.info.field.number.to_string();
            p.write_with(
                &[("constant_name", &constant), ("number", &number)],
                "public static final int $constant_name$ = $number$;\n",
            );
            field.write(p, |t, f, p| t.members(f, p));
            p.write("\n");
        }
        write_parse_from_methods(p);
        p.write(
            r"
            public static Builder newBuilder() {
              return (Builder) DEFAULT_INSTANCE.createBuilder();
            }
            public static Builder newBuilder($classname$ prototype) {
              return DEFAULT_INSTANCE.createBuilder(prototype);
            }

        ",
        );
        message_builder::write(self, p);
        self.write_dynamic_method(p);
        p.write(
            r"

            // @@protoc_insertion_point(class_scope:$full_name$)
            private static final $classname$ DEFAULT_INSTANCE;
            static {
              $simple_name$ defaultInstance = new $simple_name$();
              // New instances are implicitly immutable so no need to make
              // immutable.
              DEFAULT_INSTANCE = defaultInstance;
              com.google.protobuf.GeneratedMessageLite.registerDefaultInstance(
                $simple_name$.class, defaultInstance);
            }

            public static $classname$ getDefaultInstance() {
              return DEFAULT_INSTANCE;
            }

        ",
        );
        write_wrapper_method(self.context, self.node, p);
        p.write(r"
            public static com.google.protobuf.Parser<$simple_name$> parser() {
              return com.google.protobuf.GeneratedMessageLite.getParserForClass($simple_name$.class);
            }
        ");
        for id in &self.node.extensions {
            extension::write(self.context, *id, p);
        }
    }

    fn write_constructor(&self, p: &mut Printer) {
        p.write("private $simple_name$() {\n");
        p.with_indent(|p| {
            for field in &self.fields {
                if self.context.real_oneof(field.info.id).is_none() {
                    field.write(p, |t, f, p| t.initialization_code(f, p));
                }
            }
        });
        p.write("}\n");
    }

    fn write_dynamic_method(&self, p: &mut Printer) {
        // A message without required fields does not have to remember
        // whether it is initialized.
        let has_required_fields = self.context.has_required_fields(self.id);
        if has_required_fields {
            p.write("private byte memoizedIsInitialized = 2;\n");
        }
        p.write(
            r#"
            @java.lang.Override
            @java.lang.SuppressWarnings({"ThrowNull"})
            protected final java.lang.Object dynamicMethod(
                com.google.protobuf.GeneratedMessageLite.MethodToInvoke method,
                java.lang.Object arg0, java.lang.Object arg1) {
              switch (method) {
                case NEW_MUTABLE_INSTANCE: {
                  return new $classname$();
                }
                case NEW_BUILDER: {
                  return new Builder();
                }
                case BUILD_MESSAGE_INFO: {
        "#,
        );
        (0..4).for_each(|_| p.indent());
        message_info::write(self, p);
        (0..4).for_each(|_| p.outdent());
        p.write(r"
                }
                case GET_DEFAULT_INSTANCE: {
                  return DEFAULT_INSTANCE;
                }
                case GET_PARSER: {
                  return com.google.protobuf.GeneratedMessageLite.getParserForClass($classname$.class);
                }
        ");
        if has_required_fields {
            p.write(
                r"
                    case GET_MEMOIZED_IS_INITIALIZED: {
                      return memoizedIsInitialized;
                    }
                    case SET_MEMOIZED_IS_INITIALIZED: {
                      memoizedIsInitialized = (byte) (arg0 == null ? 0 : 1);
                      return null;
                    }
            ",
            );
        }
        p.write("  }\n  return null;\n}\n\n");
    }
}

fn write_oneof(cx: &Context, id: OneofId, p: &mut Printer) {
    p.write(
        r"
        private int $oneof_name$Case_ = 0;
        private java.lang.Object $oneof_name$_;
        public enum $oneof_capitalized_name$Case
            implements com.google.protobuf.AbstractMessageLite.InternalOneOfEnum {
    ",
    );
    write_case_enum(
        cx,
        id,
        r"
            /**
             * @deprecated Use {@link #forNumber(int)} instead.
             */
        ",
        "@java.lang.Override public int getNumber() {\n",
        p,
    );
    p.write(
        r"
        @java.lang.Override
        public $oneof_capitalized_name$Case
        get$oneof_capitalized_name$Case() {
          return $oneof_capitalized_name$Case.forNumber(
              $oneof_name$Case_);
        }

        private void clear$oneof_capitalized_name$() {
          $oneof_name$Case_ = 0;
          $oneof_name$_ = null;
        }

    ",
    );
}

fn write_parse_from_methods(p: &mut Printer) {
    p.write(
        r"
        public static $classname$ parseFrom(
            java.nio.ByteBuffer data)
            throws com.google.protobuf.InvalidProtocolBufferException {
          return com.google.protobuf.GeneratedMessageLite.parseFrom(
              DEFAULT_INSTANCE, data);
        }
        public static $classname$ parseFrom(
            java.nio.ByteBuffer data,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws com.google.protobuf.InvalidProtocolBufferException {
          return com.google.protobuf.GeneratedMessageLite.parseFrom(
              DEFAULT_INSTANCE, data, extensionRegistry);
        }
        public static $classname$ parseFrom(
            com.google.protobuf.ByteString data)
            throws com.google.protobuf.InvalidProtocolBufferException {
          return com.google.protobuf.GeneratedMessageLite.parseFrom(
              DEFAULT_INSTANCE, data);
        }
        public static $classname$ parseFrom(
            com.google.protobuf.ByteString data,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws com.google.protobuf.InvalidProtocolBufferException {
          return com.google.protobuf.GeneratedMessageLite.parseFrom(
              DEFAULT_INSTANCE, data, extensionRegistry);
        }
        public static $classname$ parseFrom(byte[] data)
            throws com.google.protobuf.InvalidProtocolBufferException {
          return com.google.protobuf.GeneratedMessageLite.parseFrom(
              DEFAULT_INSTANCE, data);
        }
        public static $classname$ parseFrom(
            byte[] data,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws com.google.protobuf.InvalidProtocolBufferException {
          return com.google.protobuf.GeneratedMessageLite.parseFrom(
              DEFAULT_INSTANCE, data, extensionRegistry);
        }
        public static $classname$ parseFrom(java.io.InputStream input)
            throws java.io.IOException {
          return com.google.protobuf.GeneratedMessageLite.parseFrom(
              DEFAULT_INSTANCE, input);
        }
        public static $classname$ parseFrom(
            java.io.InputStream input,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws java.io.IOException {
          return com.google.protobuf.GeneratedMessageLite.parseFrom(
              DEFAULT_INSTANCE, input, extensionRegistry);
        }

        public static $classname$ parseDelimitedFrom(java.io.InputStream input)
            throws java.io.IOException {
          return parseDelimitedFrom(DEFAULT_INSTANCE, input);
        }

        public static $classname$ parseDelimitedFrom(
            java.io.InputStream input,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws java.io.IOException {
          return parseDelimitedFrom(DEFAULT_INSTANCE, input, extensionRegistry);
        }
        public static $classname$ parseFrom(
            com.google.protobuf.CodedInputStream input)
            throws java.io.IOException {
          return com.google.protobuf.GeneratedMessageLite.parseFrom(
              DEFAULT_INSTANCE, input);
        }
        public static $classname$ parseFrom(
            com.google.protobuf.CodedInputStream input,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws java.io.IOException {
          return com.google.protobuf.GeneratedMessageLite.parseFrom(
              DEFAULT_INSTANCE, input, extensionRegistry);
        }

    ",
    );
}
