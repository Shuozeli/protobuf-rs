//! Builders of messages.

use crate::generator::Printer;

use super::field::FieldGenerator;
use super::message::MessageGenerator;
use crate::languages::java::bit_fields::{bit_field_count, bit_field_name, BITS_PER_FIELD};
use crate::languages::java::doc_comment::{write_message, Style};
use crate::languages::java::java_type::{packed_tag, unpacked_tag};
use crate::languages::java::template::Template;

/// Number of fields and oneofs that one method merges.
const FIELDS_PER_MERGE_METHOD: usize = 32;

/// Writes the class.
pub fn write(message: &MessageGenerator, p: &mut Printer) {
    write_message(message.context, message.id, Style::Javadoc, p);
    p.write("public static final class Builder extends\n");
    if message.has_extension_ranges() {
        p.write(
            r"
                com.google.protobuf.GeneratedMessage.ExtendableBuilder<
                  $classname$, Builder> implements
        ",
        );
    } else {
        p.write("    com.google.protobuf.GeneratedMessage.Builder<Builder> implements\n");
    }
    p.write(
        r"
            // @@protoc_insertion_point(builder_implements:$full_name$)
            $classname$OrBuilder {
    ",
    );
    p.with_indent(|p| write_members(message, p));
    p.write("}\n");
}

fn write_members(message: &MessageGenerator, p: &mut Printer) {
    let has_generated_methods = message.context.has_generated_methods();
    message.write_get_descriptor(p);
    let annotations = "@SuppressWarnings({\"rawtypes\"})\n";
    message.write_map_reflection(annotations, "internalGet", p);
    message.write_map_reflection(annotations, "internalGetMutable", p);
    message.write_field_accessor_table(p);
    write_constructors(message, p);
    write_clear(message, p);
    p.write(
        r"
        @java.lang.Override
        public com.google.protobuf.Descriptors.Descriptor
            getDescriptorForType() {
          return $fileclass$.internal_$identifier$_descriptor;
        }

        @java.lang.Override
        public $classname$ getDefaultInstanceForType() {
          return $classname$.getDefaultInstance();
        }

        @java.lang.Override
        public $classname$ build() {
          $classname$ result = buildPartial();
          if (!result.isInitialized()) {
            throw newUninitializedMessageException(result);
          }
          return result;
        }

    ",
    );
    write_build_partial(message, p);
    if message.has_extension_ranges() {
        write_extension_methods(p);
    }
    if has_generated_methods {
        write_merge_from(message, p);
        write_is_initialized(message, p);
        write_parsing(message, p);
    }
    for oneof in &message.oneofs {
        oneof.write_common_builder_methods(p);
    }
    message.write_bit_fields(p);
    for field in &message.fields {
        p.write("\n");
        field.write(p, |t, f, p| t.builder_members(f, p));
    }
    p.write("\n// @@protoc_insertion_point(builder_scope:$full_name$)\n");
}

fn write_constructors(message: &MessageGenerator, p: &mut Printer) {
    let mut fields = message.fields.iter().map(|field| &field.info);
    let has_nested_builders =
        fields.any(|info| info.field.message_type.is_some() && info.has_hasbit());
    let initialization = if has_nested_builders {
        "  maybeForceBuilderInitialization();"
    } else {
        ""
    };
    p.write_with(
        &[("force_builder_init", initialization)],
        r"
        // Construct using $classname$.newBuilder()
        private Builder() {
        $force_builder_init$
        }

        private Builder(
            com.google.protobuf.GeneratedMessage.BuilderParent parent) {
          super(parent);
        $force_builder_init$
        }
    ",
    );
    if !has_nested_builders {
        return;
    }
    p.write(
        r"
        private void maybeForceBuilderInitialization() {
          if (com.google.protobuf.GeneratedMessage
                  .alwaysUseFieldBuilders) {
    ",
    );
    p.with_indent(|p| {
        p.with_indent(|p| {
            for field in message.fields_outside_oneofs() {
                field.write(p, |t, f, p| t.field_builder_initialization_code(f, p));
            }
        });
    });
    p.write("  }\n}\n");
}

fn write_clear(message: &MessageGenerator, p: &mut Printer) {
    p.write(
        r"
        @java.lang.Override
        public Builder clear() {
          super.clear();
    ",
    );
    p.with_indent(|p| {
        for i in 0..bit_field_count(message.fields.len()) {
            p.write_with(&[("bits", &bit_field_name(i))], "$bits$ = 0;\n");
        }
        for field in &message.fields {
            field.write(p, |t, f, p| t.builder_clear_code(f, p));
        }
        for oneof in &message.oneofs {
            oneof.write_clear_code(p);
        }
    });
    p.write("  return this;\n}\n\n");
}

fn write_extension_methods(p: &mut Printer) {
    p.write(
        r"
        public <Type> Builder setExtension(
            com.google.protobuf.GeneratedMessage.GeneratedExtension<
                $classname$, Type> extension,
            Type value) {
          return super.setExtension(extension, value);
        }
        public <Type> Builder setExtension(
            com.google.protobuf.GeneratedMessage.GeneratedExtension<
                $classname$, java.util.List<Type>> extension,
            int index, Type value) {
          return super.setExtension(extension, index, value);
        }
        public <Type> Builder addExtension(
            com.google.protobuf.GeneratedMessage.GeneratedExtension<
                $classname$, java.util.List<Type>> extension,
            Type value) {
          return super.addExtension(extension, value);
        }
        public <Type> Builder clearExtension(
            com.google.protobuf.GeneratedMessage.GeneratedExtension<
                $classname$, Type> extension) {
          return super.clearExtension(extension);
        }
    ",
    );
}

/// Writes text that has no variables.
fn write_code(code: &str, p: &mut Printer) {
    p.print(&[], &code.replace('$', "$$"));
}

fn write_merge_from(message: &MessageGenerator, p: &mut Printer) {
    p.write(
        r"
        @java.lang.Override
        public Builder mergeFrom(com.google.protobuf.Message other) {
          if (other instanceof $classname$) {
            return mergeFrom(($classname$)other);
          } else {
            super.mergeFrom(other);
            return this;
          }
        }

        public Builder mergeFrom($classname$ other) {
          if (other == $classname$.getDefaultInstance()) return this;
    ",
    );
    let parts = merging_code(message);
    // Long methods are split into parts of about the same size.
    let method_count = parts.len().div_ceil(FIELDS_PER_MERGE_METHOD).min(32);
    let mut methods = Vec::new();
    if method_count > 1 {
        let mut rest = parts.as_slice();
        for i in 0..method_count {
            let (method, after) = rest.split_at(rest.len().div_ceil(method_count - i));
            methods.push(method);
            rest = after;
            p.write_with(&[("i", &i.to_string())], "  partialMergeFrom_$i$(other);\n");
        }
    } else {
        p.with_indent(|p| parts.iter().for_each(|part| write_code(part, p)));
    }
    if message.has_extension_ranges() {
        p.write("  this.mergeExtensionFields(other);\n");
    }
    p.write(
        r"
          this.mergeUnknownFields(other.getUnknownFields());
          onChanged();
          return this;
        }

    ",
    );
    for (i, method) in methods.into_iter().enumerate() {
        p.write_with(
            &[("i", &i.to_string())],
            "private void partialMergeFrom_$i$($classname$ other) {\n",
        );
        p.with_indent(|p| method.iter().for_each(|part| write_code(part, p)));
        p.write("}\n\n");
    }
}

/// The code to merge every field or oneof.
fn merging_code(message: &MessageGenerator) -> Vec<String> {
    let fields = message.fields_outside_oneofs().map(|field| {
        let mut printer = Printer::new();
        field.write(&mut printer, |t, f, p| t.merging_code(f, p));
        printer.into_string()
    });
    let oneofs = message.oneofs.iter().map(|oneof| {
        let mut printer = Printer::new();
        oneof.write_merging_code(&message.fields, &mut printer);
        printer.into_string()
    });
    fields.chain(oneofs).collect()
}

fn write_build_partial(message: &MessageGenerator, p: &mut Printer) {
    p.write(
        r"
        @java.lang.Override
        public $classname$ buildPartial() {
          $classname$ result = new $classname$(this);
    ",
    );
    for i in 0..bit_field_count(message.fields.len()) {
        p.write_with(
            &[("bits", &bit_field_name(i)), ("i", &i.to_string())],
            "  if ($bits$ != 0) { buildPartial_autosplit_$i$(result); }\n",
        );
    }
    p.write(
        r"
          onBuilt();
          return result;
        }

    ",
    );
    let chunks = message.order_of_bits.chunks(BITS_PER_FIELD);
    for (i, positions) in chunks.enumerate() {
        let bits = bit_field_name(i);
        p.write_with(
            &[("bits", &bits), ("i", &i.to_string())],
            r"
            private void buildPartial_autosplit_$i$($classname$ result) {
              int from_$bits$ = $bits$;
              int to_$bits$ = 0;
        ",
        );
        p.with_indent(|p| {
            for position in positions {
                message.fields[*position].write(p, |t, f, p| t.building_code(f, p));
            }
            for oneof in &message.oneofs {
                oneof.write_building_code(i, p);
            }
        });
        p.write_with(&[("bits", &bits)], "  result.$bits$ |= to_$bits$;\n}\n\n");
    }
}

fn write_parsing(message: &MessageGenerator, p: &mut Printer) {
    p.write(
        r"
        @java.lang.Override
        public Builder mergeFrom(
            com.google.protobuf.CodedInputStream input,
            com.google.protobuf.ExtensionRegistryLite extensionRegistry)
            throws java.io.IOException {
          java.util.Objects.requireNonNull(extensionRegistry);
          try {
            boolean done = false;
            while (!done) {
              int tag = input.readTag();
              switch (tag) {
                case 0:
                  done = true;
                  break;
    ",
    );
    (0..4).for_each(|_| p.indent());
    let mut sorted: Vec<&FieldGenerator> = message.fields.iter().collect();
    sorted.sort_by_key(|field| field.info.field.number);
    for field in sorted {
        let node = field.info.field;
        write_case(unpacked_tag(node), p, |p| {
            field.write(p, |t, f, p| t.builder_parsing_code(f, p));
        });
        // Fields that can be packed are accepted in both encodings.
        if node.is_packable() {
            write_case(packed_tag(node), p, |p| {
                field.write(p, |t, f, p| t.builder_parsing_code_from_packed(f, p));
            });
        }
    }
    (0..4).for_each(|_| p.outdent());
    p.write(
        r"
                default: {
                  if (!super.parseUnknownField(input, extensionRegistry, tag)) {
                    done = true; // was an endgroup tag
                  }
                  break;
                } // default:
              } // switch (tag)
            } // while (!done)
          } catch (com.google.protobuf.InvalidProtocolBufferException e) {
            throw e.unwrapIOException();
          } finally {
            onChanged();
          } // finally
          return this;
        }
    ",
    );
}

fn write_case(tag: i32, p: &mut Printer, write: impl FnOnce(&mut Printer)) {
    let tag = tag.to_string();
    p.write_with(&[("tag", &tag)], "case $tag$: {\n");
    p.with_indent(write);
    p.write_with(&[("tag", &tag)], "  break;\n} // case $tag$\n");
}

fn write_is_initialized(message: &MessageGenerator, p: &mut Printer) {
    p.write("@java.lang.Override\npublic final boolean isInitialized() {\n");
    if message.context.has_required_fields(message.id) {
        p.with_indent(|p| message.write_initialization_checks("return false;\n", p));
    }
    p.write("  return true;\n}\n\n");
}
