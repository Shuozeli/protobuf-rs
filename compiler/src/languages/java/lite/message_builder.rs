//! Builders of messages for the lite runtime.

use crate::generator::Printer;

use super::message::MessageGenerator;
use crate::languages::java::doc_comment::{write_message, Style};
use crate::languages::java::template::Template;

/// Writes the class.
pub fn write(message: &MessageGenerator, p: &mut Printer) {
    write_message(message.context, message.id, Style::Javadoc, p);
    let extendable = if message.has_extension_ranges() {
        "Extendable"
    } else {
        ""
    };
    p.write_with(
        &[("extendable", extendable)],
        r"
        public static final class Builder extends
            com.google.protobuf.GeneratedMessageLite.$extendable$Builder<
              $classname$, Builder> implements
            // @@protoc_insertion_point(builder_implements:$full_name$)
            $classname$OrBuilder {
          // Construct using $classname$.newBuilder()
          private Builder() {
            super(DEFAULT_INSTANCE);
          }

    ",
    );
    p.with_indent(|p| write_members(message, p));
    p.write("}\n");
}

fn write_members(message: &MessageGenerator, p: &mut Printer) {
    message.for_each_oneof(p, |_, p| {
        p.write(
            r"
            @java.lang.Override
            public $oneof_capitalized_name$Case
                get$oneof_capitalized_name$Case() {
              return instance.get$oneof_capitalized_name$Case();
            }

            public Builder clear$oneof_capitalized_name$() {
              copyOnWrite();
              instance.clear$oneof_capitalized_name$();
              return this;
            }

        ",
        );
    });
    for field in &message.fields {
        p.write("\n");
        field.write(p, |t, f, p| t.builder_members(f, p));
    }
    p.write("\n// @@protoc_insertion_point(builder_scope:$full_name$)\n");
}
