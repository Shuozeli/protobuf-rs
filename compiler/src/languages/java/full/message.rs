//! Messages.

use crate::analyzer::pool::{Message, MessageId};
use crate::generator::{sub, Printer};

use super::field::FieldGenerator;
use super::oneof::OneofGenerator;
use super::{enums, extension, message_builder};
use crate::languages::java::bit_fields::{bit_field_count, bit_field_name};
use crate::languages::java::context::Context;
use crate::languages::java::doc_comment::{write_message, Style};
use crate::languages::java::headers::{write_generated_annotation, write_static_version_check};
use crate::languages::java::java_type::JavaType;
use crate::languages::java::names::{field_constant_name, static_identifier};
use crate::languages::java::template::Template;
use crate::languages::java::variables::Variables;

/// Number of fields for which one method computes the size.
const FIELDS_PER_SIZE_METHOD: usize = 32;

/// Writes the code for a message.
pub struct MessageGenerator<'a> {
    pub context: &'a Context<'a>,
    pub id: MessageId,
    pub node: &'a Message,
    /// The fields in the order of their declarations.
    pub fields: Vec<FieldGenerator<'a>>,
    /// Positions of the fields in the order of their bits.
    pub order_of_bits: Vec<usize>,
    pub oneofs: Vec<OneofGenerator<'a>>,
    pub variables: Variables,
}

impl<'a> MessageGenerator<'a> {
    pub fn new(context: &'a Context<'a>, id: MessageId) -> Self {
        let node = &context.pool[id];
        let order_of_bits = order_of_bits(context, node);
        let mut bits = vec![0; node.fields.len()];
        for (bit, position) in order_of_bits.iter().enumerate() {
            bits[*position] = bit;
        }
        let fields = node.fields.iter().zip(bits);
        let fields: Vec<FieldGenerator> = fields
            .map(|(id, bit)| FieldGenerator::new(context, *id, bit))
            .collect();
        let oneofs = context.real_oneofs(id).into_iter();
        let oneofs = oneofs
            .map(|id| OneofGenerator::new(context, id, &fields))
            .collect();
        let options = node.settings.options.as_ref();
        let is_deprecated = options.and_then(|options| options.deprecated);
        let is_own_file = context.classes.message_has_own_file(id);
        let mut variables = Variables::default();
        variables.add("simple_name", &node.name);
        variables.add("classname", context.classes.message(id));
        variables.add("fileclass", context.classes.file(node.file));
        variables.add("identifier", static_identifier(&node.full_name));
        variables.add("full_name", &node.full_name);
        variables.add("static", if is_own_file { "" } else { "static " });
        variables.add("deprecation", Context::deprecation(is_deprecated));
        Self {
            context,
            id,
            node,
            fields,
            order_of_bits,
            oneofs,
            variables,
        }
    }

    pub fn has_extension_ranges(&self) -> bool {
        !self.node.extension_ranges.is_empty()
    }

    fn uses_message_set_format(&self) -> bool {
        self.context.pool.is_message_set(self.id)
    }

    /// Writes the interface that the message and its builder have in common.
    pub fn write_interface(&self, p: &mut Printer) {
        self.variables.with(p, |p| {
            write_generated_annotation(self.context, self.id, p);
            p.write(
                r"
                $deprecation$public interface $simple_name$OrBuilder extends
                    // @@protoc_insertion_point(interface_extends:$full_name$)
            ",
            );
            if self.has_extension_ranges() {
                p.write(
                    r"
                        com.google.protobuf.GeneratedMessage.
                            ExtendableMessageOrBuilder<$simple_name$> {
                ",
                );
            } else {
                p.write("    com.google.protobuf.MessageOrBuilder {\n");
            }
            p.with_indent(|p| {
                for field in &self.fields {
                    p.write("\n");
                    field.write(p, |t, f, p| t.interface_members(f, p));
                }
                for oneof in &self.oneofs {
                    oneof.write_interface_members(p);
                }
            });
            p.write("}\n");
        });
    }

    /// Writes the class.
    pub fn write_class(&self, p: &mut Printer) {
        self.variables.with(p, |p| {
            write_message(self.context, self.id, Style::Javadoc, p);
            write_generated_annotation(self.context, self.id, p);
            let builder_type = self.write_declaration(p);
            p.write("private static final long serialVersionUID = 0L;\n");
            p.with_indent(|p| {
                write_static_version_check(&self.node.name, p);
                p.write_with(
                    &[("buildertype", &builder_type)],
                    r"
                    // Use $simple_name$.newBuilder() to construct.
                    private $simple_name$($buildertype$ builder) {
                      super(builder);
                    }
                    private $simple_name$() {
                ",
                );
                p.with_indent(|p| {
                    for field in self.fields_outside_oneofs() {
                        field.write(p, |t, f, p| t.initialization_code(f, p));
                    }
                });
                p.write("}\n\n");
                self.write_members(p);
            });
            p.write("}\n\n");
        });
    }

    /// Writes the start of the class. Returns the type its constructor takes.
    fn write_declaration(&self, p: &mut Printer) -> String {
        p.write("$deprecation$public $static$final class $simple_name$ extends\n");
        let builder_type = if self.has_extension_ranges() {
            p.write(
                r"
                    com.google.protobuf.GeneratedMessage.ExtendableMessage<
                      $simple_name$> implements
            ",
            );
            format!(
                "com.google.protobuf.GeneratedMessage.ExtendableBuilder<{}, ?>",
                p.variable("classname")
            )
        } else {
            p.write("    com.google.protobuf.GeneratedMessage implements\n");
            "com.google.protobuf.GeneratedMessage.Builder<?>".to_string()
        };
        p.write(
            r"
                // @@protoc_insertion_point(message_implements:$full_name$)
                $simple_name$OrBuilder {
        ",
        );
        builder_type
    }

    /// Fields that are not in a oneof, except one for `optional`.
    pub fn fields_outside_oneofs(&self) -> impl Iterator<Item = &FieldGenerator<'a>> {
        let fields = self.fields.iter();
        fields.filter(|field| self.context.real_oneof(field.info.id).is_none())
    }

    fn write_members(&self, p: &mut Printer) {
        self.write_descriptor_methods(p);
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
        self.write_bit_fields(p);
        for oneof in &self.oneofs {
            oneof.write_members(p);
        }
        if self.node.full_name == "google.protobuf.Any" {
            write_any_methods(p);
        }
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
        if self.context.has_generated_methods() {
            self.write_is_initialized(p);
            self.write_serialization(p);
            self.write_equals(p);
            self.write_hash_code(p);
        }
        write_parse_from_methods(p);
        self.write_builder(p);
        p.write(
            r"

            // @@protoc_insertion_point(class_scope:$full_name$)
            private static final $classname$ DEFAULT_INSTANCE;
            static {
              DEFAULT_INSTANCE = new $classname$();
            }

            public static $classname$ getDefaultInstance() {
              return DEFAULT_INSTANCE;
            }

        ",
        );
        write_wrapper_method(self.context, self.node, p);
        write_parser(p);
        for id in &self.node.extensions {
            extension::write(self.context, *id, p);
        }
    }

    pub fn write_bit_fields(&self, p: &mut Printer) {
        for i in 0..bit_field_count(self.fields.len()) {
            let name = bit_field_name(i);
            p.write_with(&[("bits", &name)], "private int $bits$;\n");
        }
    }

    /// Writes methods for reflection, which the builder has too.
    pub fn write_get_descriptor(&self, p: &mut Printer) {
        if !self.lacks_descriptor_accessor() {
            p.write(
                r"
                public static final com.google.protobuf.Descriptors.Descriptor
                    getDescriptor() {
                  return $fileclass$.internal_$identifier$_descriptor;
                }

            ",
            );
        }
    }

    fn lacks_descriptor_accessor(&self) -> bool {
        let options = self.node.settings.options.as_ref();
        options.is_some_and(|options| options.no_standard_descriptor_accessor == Some(true))
    }

    pub fn write_field_accessor_table(&self, p: &mut Printer) {
        p.write(
            r"
            @java.lang.Override
            protected com.google.protobuf.GeneratedMessage.FieldAccessorTable
                internalGetFieldAccessorTable() {
              return $fileclass$.internal_$identifier$_fieldAccessorTable
                  .ensureFieldAccessorsInitialized(
                      $classname$.class, $classname$.Builder.class);
            }

        ",
        );
    }

    /// Writes a method that finds the map fields by number.
    pub fn write_map_reflection(&self, annotations: &str, prefix: &str, p: &mut Printer) {
        let pool = self.context.pool;
        let maps = self.fields.iter();
        let maps: Vec<_> = maps.filter(|f| pool.is_map(f.info.id)).collect();
        if maps.is_empty() {
            return;
        }
        p.write(annotations);
        p.write_with(
            &[("prefix", prefix)],
            r"
            protected com.google.protobuf.MapFieldReflectionAccessor $prefix$MapFieldReflection(
                int number) {
              switch (number) {
        ",
        );
        for field in maps {
            let number = field.info.field.number.to_string();
            let name = &self.context.field_names(field.info.id).capitalized_name;
            p.write_with(
                &[("number", &number), ("prefix", prefix), ("name", name)],
                "    case $number$:\n      return $prefix$$name$();\n",
            );
        }
        p.write(
            r#"
                default:
                  throw new RuntimeException(
                      "Invalid map field number: " + number);
              }
            }
        "#,
        );
    }

    fn write_descriptor_methods(&self, p: &mut Printer) {
        self.write_get_descriptor(p);
        p.write(
            r"
            @java.lang.Override
            public com.google.protobuf.Descriptors.Descriptor getDescriptorForType() {
              return $fileclass$.internal_$identifier$_descriptor;
            }

        ",
        );
        let annotations = "@SuppressWarnings({\"rawtypes\"})\n@java.lang.Override\n";
        self.write_map_reflection(annotations, "internalGet", p);
        self.write_field_accessor_table(p);
    }

    fn write_is_initialized(&self, p: &mut Printer) {
        p.write(
            r"
            private byte memoizedIsInitialized = -1;
            @java.lang.Override
            public final boolean isInitialized() {
              byte isInitialized = memoizedIsInitialized;
              if (isInitialized == 1) return true;
              if (isInitialized == 0) return false;

        ",
        );
        p.with_indent(|p| {
            self.write_initialization_checks("memoizedIsInitialized = 0;\nreturn false;\n", p);
        });
        p.write(
            r"
              memoizedIsInitialized = 1;
              return true;
            }

        ",
        );
    }

    /// Writes code that runs statements if a required field is missing.
    pub fn write_initialization_checks(&self, statements: &str, p: &mut Printer) {
        let pool = self.context.pool;
        for info in self.fields.iter().map(|field| &field.info) {
            if info.field.is_required() {
                let name = &self.context.field_names(info.id).capitalized_name;
                p.with_variables(vec![sub("name", name)], |p| {
                    write_check(&["if (!has$name$()) {\n"], statements, p);
                });
            }
        }
        for info in self.fields.iter().map(|field| &field.info) {
            let message = info.field.message_type;
            let Some(message) = message.filter(|id| self.context.has_required_fields(*id)) else {
                continue;
            };
            let mut item_type = message;
            let conditions: &[&str] = if info.field.is_required() {
                &["if (!get$name$().isInitialized()) {\n"]
            } else if pool.is_map(info.id) {
                item_type = pool[info.map_fields().1].message_type.unwrap_or(message);
                &[
                    "for ($type$ item : get$name$Map().values()) {\n",
                    "if (!item.isInitialized()) {\n",
                ]
            } else if info.field.is_repeated() {
                &[
                    "for (int i = 0; i < get$name$Count(); i++) {\n",
                    "if (!get$name$(i).isInitialized()) {\n",
                ]
            } else {
                &[
                    "if (has$name$()) {\n",
                    "if (!get$name$().isInitialized()) {\n",
                ]
            };
            let name = &self.context.field_names(info.id).capitalized_name;
            let class = self.context.classes.message(item_type);
            p.with_variables(vec![sub("name", name), sub("type", class)], |p| {
                write_check(conditions, statements, p);
            });
        }
        if self.has_extension_ranges() {
            write_check(&["if (!extensionsAreInitialized()) {\n"], statements, p);
        }
    }

    fn write_serialization(&self, p: &mut Printer) {
        let mut sorted: Vec<&FieldGenerator> = self.fields.iter().collect();
        sorted.sort_by_key(|field| field.info.field.number);
        self.write_write_to(&sorted, p);
        let chunks = sorted.chunks(FIELDS_PER_SIZE_METHOD);
        let chunk_count = chunks.len();
        for (i, chunk) in chunks.enumerate() {
            p.write_with(
                &[("chunk", &i.to_string())],
                r"
                private int computeSerializedSize_$chunk$() {
                  int size = 0;
            ",
            );
            p.with_indent(|p| {
                for field in chunk {
                    field.write(p, |t, f, p| t.serialized_size_code(f, p));
                }
            });
            p.write("  return size;\n}\n");
        }
        p.write(
            r"
            @java.lang.Override
            public int getSerializedSize() {
              int size = memoizedSize;
              if (size != -1) return size;

              size = 0;
        ",
        );
        for i in 0..chunk_count {
            p.write_with(
                &[("chunk", &i.to_string())],
                "  size += computeSerializedSize_$chunk$();\n",
            );
        }
        let as_message_set = if self.uses_message_set_format() {
            "AsMessageSet"
        } else {
            ""
        };
        p.with_variables(vec![sub("as_message_set", as_message_set)], |p| {
            if self.has_extension_ranges() {
                p.write("  size += extensionsSerializedSize$as_message_set$();\n");
            }
            p.write(
                r"
                  size += getUnknownFields().getSerializedSize$as_message_set$();
                  memoizedSize = size;
                  return size;
                }

            ",
            );
        });
    }

    fn write_write_to(&self, sorted: &[&FieldGenerator], p: &mut Printer) {
        p.write(
            r"
            @java.lang.Override
            public void writeTo(com.google.protobuf.CodedOutputStream output)
                                throws java.io.IOException {
        ",
        );
        p.indent();
        // Packed fields need the sizes that this stores.
        if sorted.iter().any(|field| field.info.field.is_packed()) {
            p.write("getSerializedSize();\n");
        }
        if self.has_extension_ranges() {
            let serializer = if self.uses_message_set_format() {
                "newMessageSetExtensionSerializer"
            } else {
                "newExtensionSerializer"
            };
            p.write_with(
                &[("serializer", serializer)],
                r"
                com.google.protobuf.GeneratedMessage
                  .ExtendableMessage.ExtensionSerializer
                    extensionWriter = $serializer$();
            ",
            );
        }
        self.write_serialization_of_fields_and_extensions(sorted, p);
        if self.uses_message_set_format() {
            p.write("getUnknownFields().writeAsMessageSetTo(output);\n");
        } else {
            p.write("getUnknownFields().writeTo(output);\n");
        }
        p.outdent();
        p.write("}\n");
    }

    fn write_serialization_of_fields_and_extensions(
        &self,
        sorted: &[&FieldGenerator],
        p: &mut Printer,
    ) {
        let write_extensions = |end: i32, p: &mut Printer| {
            p.write_with(
                &[("end", &end.to_string())],
                "extensionWriter.writeUntil($end$, output);\n",
            );
        };
        let ranges = self.node.extension_ranges.iter();
        let mut ends: Vec<i32> = ranges.map(|range| range.end).collect();
        ends.sort_unstable();
        let mut ends = ends.as_slice();
        for field in sorted {
            let number = field.info.field.number;
            let (before, after) = ends.split_at(ends.partition_point(|end| *end <= number));
            if let Some(end) = before.last() {
                write_extensions(*end, p);
            }
            ends = after;
            field.write(p, |t, f, p| t.serialization_code(f, p));
        }
        if let Some(end) = ends.last() {
            write_extensions(*end, p);
        }
    }

    /// Writes code for all fields outside of oneofs, with a check if they
    /// know whether they are set.
    fn write_for_each_field(
        &self,
        check: &str,
        write: impl Fn(&FieldGenerator, &mut Printer),
        p: &mut Printer,
    ) {
        for field in self.fields_outside_oneofs() {
            if !field.info.field.has_presence() {
                write(field, p);
                continue;
            }
            let name = &self.context.field_names(field.info.id).capitalized_name;
            p.write_with(&[("name", name)], check);
            p.with_indent(|p| write(field, p));
            p.write("}\n");
        }
    }

    fn write_equals(&self, p: &mut Printer) {
        p.write(
            r"
            @java.lang.Override
            public boolean equals(final java.lang.Object obj) {
              if (obj == this) {
               return true;
              }
              if (!(obj instanceof $classname$)) {
                return super.equals(obj);
              }
              $classname$ other = ($classname$) obj;

        ",
        );
        p.indent();
        self.write_for_each_field(
            r"
                if (has$name$() != other.has$name$()) return false;
                if (has$name$()) {
            ",
            |field, p| field.write(p, |t, f, p| t.equals_code(f, p)),
            p,
        );
        for oneof in &self.oneofs {
            oneof.write_equals_code(&self.fields, p);
        }
        p.write("if (!getUnknownFields().equals(other.getUnknownFields())) return false;\n");
        if self.has_extension_ranges() {
            p.write("if (!extensionsEquals(other)) return false;\n");
        }
        p.write("return true;\n");
        p.outdent();
        p.write("}\n\n");
    }

    fn write_hash_code(&self, p: &mut Printer) {
        p.write(
            r"
            @java.lang.Override
            public int hashCode() {
              if (memoizedHashCode != 0) {
                return memoizedHashCode;
              }
              int hash = 41;
        ",
        );
        p.indent();
        if self.lacks_descriptor_accessor() {
            p.write("hash = (19 * hash) + getDescriptorForType().hashCode();\n");
        } else {
            p.write("hash = (19 * hash) + getDescriptor().hashCode();\n");
        }
        self.write_for_each_field(
            "if (has$name$()) {\n",
            |field, p| field.write(p, |t, f, p| t.hash_code(f, p)),
            p,
        );
        for oneof in &self.oneofs {
            oneof.write_hash_code(&self.fields, p);
        }
        if self.has_extension_ranges() {
            p.write("hash = hashFields(hash, getExtensionFields());\n");
        }
        p.outdent();
        p.write(
            r"
              hash = (29 * hash) + getUnknownFields().hashCode();
              memoizedHashCode = hash;
              return hash;
            }

        ",
        );
    }

    fn write_builder(&self, p: &mut Printer) {
        p.write(
            r"
            @java.lang.Override
            public Builder newBuilderForType() { return newBuilder(); }
            public static Builder newBuilder() {
              return DEFAULT_INSTANCE.toBuilder();
            }
            public static Builder newBuilder($classname$ prototype) {
              return DEFAULT_INSTANCE.toBuilder().mergeFrom(prototype);
            }
            @java.lang.Override
            public Builder toBuilder() {
              return this == DEFAULT_INSTANCE
                  ? new Builder() : new Builder().mergeFrom(this);
            }

            @java.lang.Override
            protected Builder newBuilderForType(
                com.google.protobuf.GeneratedMessage.BuilderParent parent) {
              Builder builder = new Builder(parent);
              return builder;
            }
        ",
        );
        message_builder::write(self, p);
    }
}

/// Writes statements in nested blocks.
fn write_check(blocks: &[&str], statements: &str, p: &mut Printer) {
    let Some((first, rest)) = blocks.split_first() else {
        p.write(statements);
        return;
    };
    p.write(first);
    p.with_indent(|p| write_check(rest, statements, p));
    p.write("}\n");
}

/// Positions of the fields in the order in which they get bits. First come
/// those whose bit is also in the message, then others outside of oneofs.
fn order_of_bits(cx: &Context, message: &Message) -> Vec<usize> {
    let mut order: Vec<usize> = (0..message.fields.len()).collect();
    order.sort_by_key(|position| {
        let id = message.fields[*position];
        match cx.real_oneof(id) {
            Some(_) => 2,
            None if cx.pool[id].has_presence() => 0,
            None => 1,
        }
    });
    order
}

/// Writes a shortcut for the messages of `wrappers.proto`.
pub fn write_wrapper_method(cx: &Context, message: &Message, p: &mut Printer) {
    if cx.pool[cx.file].name != "google/protobuf/wrappers.proto" {
        return;
    }
    let field_type = message.fields.first().map(|id| JavaType::of(&cx.pool[*id]));
    p.write_with(
        &[(
            "field_type",
            field_type.map_or("", JavaType::primitive_name),
        )],
        r"
            public static $classname$ of($field_type$ value) {
              return newBuilder().setValue(value).build();
            }

        ",
    );
}

fn write_parser(p: &mut Printer) {
    p.write(
        r"
        private static final com.google.protobuf.Parser<$simple_name$>
            PARSER = new com.google.protobuf.AbstractParser<$simple_name$>() {
          @java.lang.Override
          public $simple_name$ parsePartialFrom(
              com.google.protobuf.CodedInputStream input,
              com.google.protobuf.ExtensionRegistryLite extensionRegistry)
              throws com.google.protobuf.InvalidProtocolBufferException {
            Builder builder = newBuilder();
            try {
              builder.mergeFrom(input, extensionRegistry);
            } catch (java.lang.Exception e) {
              wrapAndThrowParseException(e, builder);
            }
            return builder.buildPartial();
          }
        };

        public static com.google.protobuf.Parser<$simple_name$> parser() {
          return PARSER;
        }

        @java.lang.Override
        public com.google.protobuf.Parser<$simple_name$> getParserForType() {
          return PARSER;
        }

        @java.lang.Override
        public $classname$ getDefaultInstanceForType() {
          return DEFAULT_INSTANCE;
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
          return PARSER.parseFrom(data);
        }
        public static $classname$ parseFrom(
            java.nio.ByteBuffer data,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws com.google.protobuf.InvalidProtocolBufferException {
          return PARSER.parseFrom(data, extensionRegistry);
        }
        public static $classname$ parseFrom(
            com.google.protobuf.ByteString data)
            throws com.google.protobuf.InvalidProtocolBufferException {
          return PARSER.parseFrom(data);
        }
        public static $classname$ parseFrom(
            com.google.protobuf.ByteString data,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws com.google.protobuf.InvalidProtocolBufferException {
          return PARSER.parseFrom(data, extensionRegistry);
        }
        public static $classname$ parseFrom(byte[] data)
            throws com.google.protobuf.InvalidProtocolBufferException {
          return PARSER.parseFrom(data);
        }
        public static $classname$ parseFrom(
            byte[] data,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws com.google.protobuf.InvalidProtocolBufferException {
          return PARSER.parseFrom(data, extensionRegistry);
        }
        public static $classname$ parseFrom(java.io.InputStream input)
            throws java.io.IOException {
          return com.google.protobuf.GeneratedMessage
              .parseWithIOException(PARSER, input);
        }
        public static $classname$ parseFrom(
            java.io.InputStream input,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws java.io.IOException {
          return com.google.protobuf.GeneratedMessage
              .parseWithIOException(PARSER, input, extensionRegistry);
        }

        public static $classname$ parseDelimitedFrom(java.io.InputStream input)
            throws java.io.IOException {
          return com.google.protobuf.GeneratedMessage
              .parseDelimitedWithIOException(PARSER, input);
        }

        public static $classname$ parseDelimitedFrom(
            java.io.InputStream input,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws java.io.IOException {
          return com.google.protobuf.GeneratedMessage
              .parseDelimitedWithIOException(PARSER, input, extensionRegistry);
        }
        public static $classname$ parseFrom(
            com.google.protobuf.CodedInputStream input)
            throws java.io.IOException {
          return com.google.protobuf.GeneratedMessage
              .parseWithIOException(PARSER, input);
        }
        public static $classname$ parseFrom(
            com.google.protobuf.CodedInputStream input,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws java.io.IOException {
          return com.google.protobuf.GeneratedMessage
              .parseWithIOException(PARSER, input, extensionRegistry);
        }

    ",
    );
}

fn write_any_methods(p: &mut Printer) {
    p.write(
        r#"
        private static String getTypeUrl(
            java.lang.String typeUrlPrefix,
            com.google.protobuf.Descriptors.Descriptor descriptor) {
          return typeUrlPrefix.endsWith("/")
              ? typeUrlPrefix + descriptor.getFullName()
              : typeUrlPrefix + "/" + descriptor.getFullName();
        }

        private static String getTypeNameFromTypeUrl(
            java.lang.String typeUrl) {
          int pos = typeUrl.lastIndexOf('/');
          return pos == -1 ? "" : typeUrl.substring(pos + 1);
        }

        public static <T extends com.google.protobuf.Message> Any pack(
            T message) {
          return Any.newBuilder()
              .setTypeUrl(getTypeUrl("type.googleapis.com",
                                     message.getDescriptorForType()))
              .setValue(message.toByteString())
              .build();
        }

        /**
         * Packs a message using the given type URL prefix. The type URL will
         * be constructed by concatenating the message type's full name to the
         * prefix with an optional "/" separator if the prefix doesn't end
         * with "/" already.
         */
        public static <T extends com.google.protobuf.Message> Any pack(
            T message, java.lang.String typeUrlPrefix) {
          return Any.newBuilder()
              .setTypeUrl(getTypeUrl(typeUrlPrefix,
                                     message.getDescriptorForType()))
              .setValue(message.toByteString())
              .build();
        }

        public <T extends com.google.protobuf.Message> boolean is(
            java.lang.Class<T> clazz) {
          T defaultInstance =
              com.google.protobuf.Internal.getDefaultInstance(clazz);
          return getTypeNameFromTypeUrl(getTypeUrl()).equals(
              defaultInstance.getDescriptorForType().getFullName());
        }

        public boolean isSameTypeAs(com.google.protobuf.Message message) {
          return getTypeNameFromTypeUrl(getTypeUrl()).equals(
              message.getDescriptorForType().getFullName());
        }

        @SuppressWarnings("serial")
        private volatile com.google.protobuf.Message cachedUnpackValue;

        @java.lang.SuppressWarnings("unchecked")
        public <T extends com.google.protobuf.Message> T unpack(
            java.lang.Class<T> clazz)
            throws com.google.protobuf.InvalidProtocolBufferException {
          boolean invalidClazz = false;
          if (cachedUnpackValue != null) {
            if (cachedUnpackValue.getClass() == clazz) {
              return (T) cachedUnpackValue;
            }
            invalidClazz = true;
          }
          if (invalidClazz || !is(clazz)) {
            throw new com.google.protobuf.InvalidProtocolBufferException(
                "Type of the Any message does not match the given class.");
          }
          T defaultInstance =
              com.google.protobuf.Internal.getDefaultInstance(clazz);
          T result = (T) defaultInstance.getParserForType()
              .parseFrom(getValue());
          cachedUnpackValue = result;
          return result;
        }

        @java.lang.SuppressWarnings("unchecked")
        public <T extends com.google.protobuf.Message> T unpackSameTypeAs(T message)
            throws com.google.protobuf.InvalidProtocolBufferException {
          boolean invalidValue = false;
          if (cachedUnpackValue != null) {
            if (cachedUnpackValue.getClass() == message.getClass()) {
              return (T) cachedUnpackValue;
            }
            invalidValue = true;
          }
          if (invalidValue || !isSameTypeAs(message)) {
            throw new com.google.protobuf.InvalidProtocolBufferException(
                "Type of the Any message does not match the given exemplar.");
          }
          T result = (T) message.getParserForType().parseFrom(getValue());
          cachedUnpackValue = result;
          return result;
        }

    "#,
    );
}
