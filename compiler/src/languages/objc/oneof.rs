//! Oneofs of messages.

use crate::analyzer::pool::{Oneof, OneofId};
use crate::generator::{call, sub, Printer, Sub};
use crate::languages::objc::comments::CommentStyle;
use crate::languages::objc::context::Context;

pub struct OneofGenerator<'a> {
    context: &'a Context<'a>,
    oneof: &'a Oneof,
    enum_name: String,
    pub name: String,
    capitalized_name: String,
    message_class: String,
}

impl<'a> OneofGenerator<'a> {
    pub fn new(context: &'a Context<'a>, id: OneofId) -> Self {
        let oneof = &context.pool[id];
        let names = context.names;
        Self {
            context,
            oneof,
            enum_name: names.oneof_enum(id),
            name: names.oneof(id),
            capitalized_name: names.capitalized_oneof(id),
            message_class: names.class(oneof.containing_type),
        }
    }

    fn variables(&self) -> Vec<Sub<'static>> {
        vec![
            sub("enum_name", &self.enum_name),
            sub("name", &self.name),
            sub("capitalized_name", &self.capitalized_name),
            sub("message_class", &self.message_class),
            sub("index", self.oneof.index),
        ]
    }

    pub fn write_enum(&self, p: &mut Printer) {
        let mut variables = self.variables();
        variables.push(call("cases", |p| {
            for id in &self.oneof.fields {
                p.emit(
                    vec![
                        sub("field_name", self.context.names.capitalized_field(*id)),
                        sub("number", self.context.pool[*id].number),
                    ],
                    "$enum_name$_$field_name$ = $number$,\n",
                );
            }
        }));
        p.emit(
            variables,
            r#"
              typedef GPB_ENUM($enum_name$) {
                $enum_name$_GPBUnsetOneOfCase = 0,
                $cases$
              };
            "#,
        );
        p.emit(vec![], "\n");
    }

    pub fn write_property(&self, p: &mut Printer) {
        self.context
            .comments
            .write(p, &self.oneof.path, CommentStyle::Normal);
        p.emit(
            self.variables(),
            r#"
              @property(nonatomic, readonly) $enum_name$ $name$OneOfCase;
            "#,
        );
        p.emit(vec![], "\n");
    }

    pub fn write_property_implementation(&self, p: &mut Printer) {
        p.emit(self.variables(), "@dynamic $name$OneOfCase;\n");
    }

    pub fn write_clear_function_declaration(&self, p: &mut Printer) {
        p.emit(
            self.variables(),
            r#"
              /**
               * Clears whatever value was set for the oneof '$name$'.
               **/
              void $message_class$_Clear$capitalized_name$OneOfCase($message_class$ *message);
            "#,
        );
    }

    pub fn write_clear_function(&self, p: &mut Printer) {
        p.emit(
            self.variables(),
            r#"
              void $message_class$_Clear$capitalized_name$OneOfCase($message_class$ *message) {
                GPBDescriptor *descriptor = [$message_class$ descriptor];
                GPBOneofDescriptor *oneof = [descriptor.oneofs objectAtIndex:$index$];
                GPBClearOneof(message, oneof);
              }
            "#,
        );
    }
}
