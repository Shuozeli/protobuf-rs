//! Enums.

use crate::analyzer::pool::{Enum, EnumId, EnumValue, EnumValueId};
use crate::generator::number_format::c_escape;
use crate::generator::{call, sub, Printer};
use crate::languages::objc::comments::CommentStyle;
use crate::languages::objc::context::Context;
use crate::languages::objc::field_types::string_literal;
use crate::languages::objc::names::undo_enum_value_name;
use crate::languages::objc::text_format::DecodeData;
use std::collections::HashSet;

/// Bytes in each line of a long string literal.
const BYTES_PER_LINE: usize = 40;

/// Writes bytes as string literals on lines of their own, and a semicolon.
pub fn write_string_literals(p: &mut Printer, bytes: &[u8]) {
    let mut lines = bytes.chunks(BYTES_PER_LINE).peekable();
    while let Some(line) = lines.next() {
        let end = if lines.peek().is_some() { "" } else { ";" };
        p.emit(
            vec![sub("data", string_literal(line)), sub("end", end)],
            "\"$data$\"$end$\n",
        );
    }
}

/// The number as an expression. Some compilers read the lowest number as two
/// tokens of which the second one is too large.
fn number_expression(number: i32) -> String {
    match number {
        i32::MIN => format!("{} - 1", number + 1),
        _ => number.to_string(),
    }
}

/// A value with its names in the generated code.
struct Value<'a> {
    value: &'a EnumValue,
    name: String,
    /// Whether another value before it has the same number.
    is_alias: bool,
    /// Whether the header leaves it out because its name is taken.
    is_hidden: bool,
}

pub struct EnumGenerator<'a> {
    context: &'a Context<'a>,
    node: &'a Enum,
    name: String,
    values: Vec<Value<'a>>,
    /// Names of the values without the name of the enum, each with a zero
    /// byte at the end.
    short_names: Vec<u8>,
    decode_data: DecodeData,
}

impl<'a> EnumGenerator<'a> {
    pub fn new(context: &'a Context<'a>, id: EnumId) -> Result<Self, String> {
        let node = &context.pool[id];
        let mut short_names = Vec::new();
        let mut decode_data = DecodeData::default();
        for (key, id) in (0..).zip(&node.values) {
            let name = &context.pool[*id].name;
            let short_name = context.names.short_enum_value(*id);
            if undo_enum_value_name(&short_name) != *name {
                decode_data.add(key, &short_name, name)?;
            }
            short_names.extend(short_name.bytes().chain([0]));
        }
        Ok(Self {
            context,
            node,
            name: context.names.enumeration(id),
            values: named_values(context, &node.values),
            short_names,
            decode_data,
        })
    }

    pub fn write_header(&self, p: &mut Printer) {
        let node = self.node;
        let context = self.context;
        let options = node.settings.options.as_ref();
        let deprecated_attribute = context.inherited_deprecated_attribute(
            options.and_then(|options| options.deprecated),
            &node.full_name,
            node.file,
        );
        p.emit(
            vec![
                sub("enum_name", &self.name),
                call("enum_comments", |p| {
                    context.comments.write(p, &node.path, CommentStyle::Normal);
                }),
                sub("deprecated_attribute", deprecated_attribute),
                call("maybe_unknown_value", |p| {
                    if !node.is_closed() {
                        write_unknown_value(p);
                    }
                }),
                call("enum_values", |p| self.write_values(p)),
            ],
            r#"
              #pragma mark - Enum $enum_name$

              $enum_comments$
              typedef$ deprecated_attribute$ GPB_ENUM($enum_name$) {
                $maybe_unknown_value$
                $enum_values$
              };

              GPBEnumDescriptor *$enum_name$_EnumDescriptor(void);

              /**
               * Checks to see if the given value is defined by the enum or was not known at
               * the time this source was generated.
               **/
              BOOL $enum_name$_IsValidValue(int32_t value);
            "#,
        );
        p.emit(vec![], "\n");
    }

    fn write_values(&self, p: &mut Printer) {
        let mut style = CommentStyle::Normal;
        for value in self.values.iter().filter(|value| !value.is_hidden) {
            let node = value.value;
            let options = node.settings.options.as_ref();
            let deprecated_attribute = self.context.deprecated_attribute(
                options.and_then(|options| options.deprecated),
                &node.full_name,
                self.node.file,
            );
            self.context.comments.write(p, &node.path, style);
            p.emit(
                vec![
                    sub("name", &value.name),
                    sub("deprecated_attribute", deprecated_attribute),
                    sub("value", number_expression(node.number)),
                ],
                "$name$$ deprecated_attribute$ = $value$,\n",
            );
            style = CommentStyle::Separated;
        }
    }

    pub fn write_source(&self, p: &mut Printer) {
        let has_decode_data = !self.decode_data.is_empty();
        let flags = match self.node.is_closed() {
            true => "GPBEnumDescriptorInitializationFlag_IsClosed",
            false => "GPBEnumDescriptorInitializationFlag_None",
        };
        // Part of a line, so that nothing is left of it if there is no data.
        let decode_data_argument = match has_decode_data {
            true => "\n                              extraTextFormatInfo:extraTextFormatInfo",
            false => "",
        };
        p.emit(
            vec![
                sub("name", &self.name),
                call("value_names", |p| {
                    write_string_literals(p, &self.short_names);
                }),
                call("values", |p| {
                    for value in &self.values {
                        p.emit(vec![sub("value_name", &value.name)], "$value_name$,\n");
                    }
                }),
                call("maybe_decode_data", |p| {
                    if has_decode_data {
                        let data = c_escape(&self.decode_data.to_bytes());
                        p.emit(
                            vec![sub("data", data)],
                            "static const char *extraTextFormatInfo = \"$data$\";\n",
                        );
                    }
                }),
                sub("maybe_decode_data_argument", decode_data_argument),
                sub("flags", flags),
                call("enum_cases", |p| {
                    for value in self.values.iter().filter(|value| !value.is_alias) {
                        p.emit(vec![sub("value_name", &value.name)], "case $value_name$:\n");
                    }
                }),
            ],
            r#"
              #pragma mark - Enum $name$

              GPBEnumDescriptor *$name$_EnumDescriptor(void) {
                static _Atomic(GPBEnumDescriptor*) descriptor = nil;
                if (!descriptor) {
                  static const char *valueNames =
                      $value_names$
                  static const int32_t values[] = {
                      $values$
                  };
                  $maybe_decode_data$
                  GPBEnumDescriptor *worker =
                      [GPBEnumDescriptor allocDescriptorForName:GPBNSStringifySymbol($name$)
                                                 runtimeSupport:&$google_protobuf_runtime_support$
                                                     valueNames:valueNames
                                                         values:values
                                                          count:(uint32_t)(sizeof(values) / sizeof(int32_t))
                                                   enumVerifier:$name$_IsValidValue
                                                          flags:$flags$$maybe_decode_data_argument$];
                  GPBEnumDescriptor *expected = nil;
                  if (!atomic_compare_exchange_strong(&descriptor, &expected, worker)) {
                    [worker release];
                  }
                }
                return descriptor;
              }

              BOOL $name$_IsValidValue(int32_t value__) {
                switch (value__) {
                  $enum_cases$
                    return YES;
                  default:
                    return NO;
                }
              }
            "#,
        );
        p.emit(vec![], "\n");
    }
}

fn write_unknown_value(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
          /**
           * Value used if any message's field encounters a value that is not defined
           * by this enum. The message will also have C functions to get/set the rawValue
           * of the field.
           **/
          $enum_name$_GPBUnrecognizedEnumeratorValue = kGPBUnrecognizedEnumeratorValue,
        "#,
    );
}

/// Finds the names of the values. An alias with the same name as an earlier
/// value is hidden.
fn named_values<'a>(context: &Context<'a>, ids: &[EnumValueId]) -> Vec<Value<'a>> {
    let mut numbers = HashSet::new();
    let mut names = HashSet::new();
    let values = ids.iter().map(|id| {
        let value = &context.pool[*id];
        let name = context.names.enum_value(*id);
        let is_alias = !numbers.insert(value.number);
        let is_new_name = names.insert(name.clone());
        Value {
            value,
            name,
            is_alias,
            is_hidden: is_alias && !is_new_name,
        }
    });
    values.collect()
}
