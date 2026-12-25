//! Enums with the feature `large_enum`. They are classes whose constants are
//! spread over several interfaces, because the size of a class is limited.

use crate::analyzer::pool::{EnumId, EnumValueId, Symbol};
use crate::generator::{call, sub, Printer};

use crate::languages::java::context::Context;
use crate::languages::java::doc_comment::write_enum_value;
use crate::languages::java::enums::is_deprecated;
use crate::languages::java::full::enums::descriptor_expression;
use crate::languages::java::headers::write_version_check;
use crate::languages::java::template::Template;

/// Number of values in one interface.
const VALUES_PER_INTERFACE: usize = 1000;

struct LargeEnum<'a> {
    cx: &'a Context<'a>,
    id: EnumId,
    name: &'a str,
    values: &'a [EnumValueId],
    is_open: bool,
    interface_count: usize,
    /// Stands between the name of the enum and the number of an interface.
    separator: &'static str,
}

pub fn write(cx: &Context, id: EnumId, p: &mut Printer) {
    let node = &cx.pool[id];
    let interface_count = node.values.len().div_ceil(VALUES_PER_INTERFACE);
    let parent = node.full_name.strip_suffix(&node.name).unwrap_or("");
    let has_conflict = (0..interface_count).any(|i| {
        let name = format!("{parent}{}{i}", node.name);
        matches!(cx.pool.find_symbol(&name), Some(Symbol::Enum(id)) if cx.pool[id].file == node.file)
    });
    let large_enum = LargeEnum {
        cx,
        id,
        name: &node.name,
        values: &node.values,
        is_open: !node.is_closed(),
        interface_count,
        separator: if has_conflict { "_" } else { "" },
    };
    p.with_variables(
        vec![
            sub("classname", large_enum.name),
            sub("count_sep", large_enum.separator),
        ],
        |p| {
            large_enum.write_class(p);
            for count in 0..interface_count {
                large_enum.write_interface(count, p);
            }
        },
    );
}

impl LargeEnum<'_> {
    /// The first value with the same number if it is another one.
    fn canonical_value(&self, id: EnumValueId) -> Option<EnumValueId> {
        let pool = self.cx.pool;
        let first = pool.find_enum_value_by_number(self.id, pool[id].number);
        first.filter(|first| *first != id)
    }

    fn write_class(&self, p: &mut Printer) {
        let node = &self.cx.pool[self.id];
        let options = node.settings.options.as_ref();
        let is_deprecated = options.is_some_and(|options| options.deprecated == Some(true));
        let is_lite = self.cx.options.enforce_lite;
        let interfaces = (0..self.interface_count)
            .map(|count| format!("{}{}{count}", self.name, self.separator))
            .collect::<Vec<_>>()
            .join(", ");
        p.emit(
            vec![
                sub(
                    "static",
                    if self.cx.classes.enum_has_own_file(self.id) {
                        " "
                    } else {
                        " static "
                    },
                ),
                sub(
                    "deprecation",
                    if is_deprecated {
                        "@java.lang.Deprecated"
                    } else {
                        ""
                    },
                ),
                sub("unrecognized_index", self.values.len()),
                sub(
                    "proto_enum_class",
                    if is_lite {
                        "com.google.protobuf.Internal.EnumLite"
                    } else {
                        "com.google.protobuf.ProtocolMessageEnum"
                    },
                ),
                sub("interface_names", interfaces),
                call("gen_code_version_validator", |p| {
                    if !is_lite {
                        write_version_check(self.name, p);
                    }
                }),
                call("check_number", |p| self.write_number_check(p)),
                call("for_number_func", |p| self.write_for_number(p)),
                call("value_of_func", |p| self.write_value_of(p)),
                call("canonical_values_func", |p| self.write_values(p)),
                call("verifier", |p| {
                    if is_lite {
                        write_verifier(p);
                    }
                }),
                call("descriptor_methods", |p| {
                    if !is_lite {
                        self.write_reflection_methods(p);
                    }
                }),
            ],
            r#"
            $deprecation$
            public$static$final class $classname$
              implements $proto_enum_class$, java.io.Serializable, $interface_names$ {
              static {
                $gen_code_version_validator$
              }

              public static final $classname$ UNRECOGNIZED = new $classname$(-1, $unrecognized_index$, "UNRECOGNIZED");

              /**
               * @param value The numeric wire value of the corresponding enum entry.
               * @return The enum associated with the given numeric wire value.
               * @deprecated Use {@link #forNumber(int)} instead.
               */
              @java.lang.Deprecated
              public static $classname$ valueOf(int value) {
                return forNumber(value);
              }

              public final int getNumber() {
                $check_number$
                return value;
              }

              /**
               * @param value The numeric wire value of the corresponding enum entry.
               * @return The enum associated with the given numeric wire value.
               */
              public static $classname$ forNumber(int value) {
                $for_number_func$
              }

              /**
               * @param name The string name of the corresponding enum entry.
               * @return The enum associated with the given string name.
               */
              public static $classname$ valueOf(String name) {
                $value_of_func$
              }

              public static $classname$[] values() {
                $canonical_values_func$
              }

              private final int value;
              private final String name;
              private final int index;

              $classname$(int v, int i, String n) {
                this.value = v;
                this.index = i;
                this.name = n;
              }

              public int index() {
                return index;
              }

              public int value() {
                return value;
              }

              public String name() {
                return name;
              }

              // For Kotlin code.
              public String getName() {
                return name;
              }

              @java.lang.Override
              public String toString() {
                return name;
              }

              public static com.google.protobuf.Internal.EnumLiteMap<$classname$> internalGetValueMap() {
                return internalValueMap;
              }

              private static final com.google.protobuf.Internal.EnumLiteMap<
                $classname$> internalValueMap =
                  new com.google.protobuf.Internal.EnumLiteMap<$classname$>() {
                    public $classname$ findValueByNumber(int number) {
                      return $classname$.forNumber(number);
                    }
                  };

              $verifier$

              $descriptor_methods$
            }
            "#,
        );
    }

    fn write_number_check(&self, p: &mut Printer) {
        if self.is_open {
            p.emit(
                vec![],
                r#"
                if (this == UNRECOGNIZED) {
                  throw new java.lang.IllegalArgumentException(
                    "Can't get the number of an unknown enum value.");
                }
                "#,
            );
        }
    }

    fn write_for_number(&self, p: &mut Printer) {
        p.emit(vec![], "$classname$ found = null;\n");
        for count in 0..self.interface_count {
            p.emit(
                vec![sub("count", count)],
                r"
                found = $classname$$count_sep$$count$.forNumber$count$(value);
                if (found != null) {
                  return found;
                }
                ",
            );
        }
        p.emit(vec![], "return null;\n");
    }

    fn write_value_of(&self, p: &mut Printer) {
        p.emit(vec![], "$classname$ found = null;\n");
        for count in 0..self.interface_count {
            p.emit(
                vec![sub("count", count)],
                r"
                found = $classname$$count_sep$$count$.valueOf$count$(name);
                if (found != null) {
                  return found;
                }
                ",
            );
        }
        p.emit(
            vec![],
            r#"
            throw new java.lang.IllegalArgumentException(
              "No enum constant $classname$." + name);
            "#,
        );
    }

    fn write_values(&self, p: &mut Printer) {
        let values = self.values.iter();
        let count = values
            .filter(|id| self.canonical_value(**id).is_none())
            .count();
        p.emit(
            vec![sub("values_size", count + 1)],
            r"
            int ordinal = 0;
            $classname$[] values = new $classname$[$values_size$];
            ",
        );
        for count in 0..self.interface_count {
            p.emit(
                vec![sub("count", count)],
                r"
                $classname$[] values$count$ = $classname$$count_sep$$count$.values$count$();
                System.arraycopy(values$count$, 0, values, ordinal, values$count$.length);
                ordinal += values$count$.length;
                ",
            );
        }
        p.emit(
            vec![sub("unrecognized_index", count)],
            r"
            values[$unrecognized_index$] = UNRECOGNIZED;
            return values;
            ",
        );
    }

    fn write_reflection_methods(&self, p: &mut Printer) {
        p.write(
            r"
                public final com.google.protobuf.Descriptors.EnumValueDescriptor
                    getValueDescriptor() {
            ",
        );
        if self.is_open {
            p.write(
                r#"
                      if (this == UNRECOGNIZED) {
                        throw new java.lang.IllegalStateException(
                            "Can't get the descriptor of an unrecognized enum value.");
                      }
                "#,
            );
        }
        p.write_with(
            &[("descriptor", &descriptor_expression(self.cx, self.id))],
            r#"
                  return getDescriptor().getValue(index());
                }
                public final com.google.protobuf.Descriptors.EnumDescriptor
                    getDescriptorForType() {
                  return getDescriptor();
                }
                public static final com.google.protobuf.Descriptors.EnumDescriptor
                    getDescriptor() {
                  return $descriptor$;
                }


                public static $classname$ valueOf(
                    com.google.protobuf.Descriptors.EnumValueDescriptor desc) {
                  if (desc.getType() != getDescriptor()) {
                    throw new java.lang.IllegalArgumentException(
                      "EnumValueDescriptor is not for this type.");
                  }
            "#,
        );
        // The indentation is a mistake of `protoc`.
        p.print(
            &[],
            r"
                  $classname$ found = $classname$.forNumber(desc.getNumber());
                  if (found != null) {
                    return found;
                  }
                  ",
        );
        if self.is_open {
            p.write("  return UNRECOGNIZED;\n");
        } else {
            p.write(
                r#"
                      throw new java.lang.IllegalArgumentException(
                          "EnumValueDescriptor has an invalid number.");
                "#,
            );
        }
        p.write("}\n");
    }

    /// Writes the interface with that number and its share of the values.
    fn write_interface(&self, count: usize, p: &mut Printer) {
        let mut chunks = self.values.chunks(VALUES_PER_INTERFACE);
        let values = chunks.nth(count).unwrap_or_default();
        let pool = self.cx.pool;
        let canonical = values.iter();
        let canonical = canonical.filter(|id| self.canonical_value(**id).is_none());
        let canonical: Vec<_> = canonical.map(|id| &pool[*id]).collect();
        let names: Vec<&str> = canonical.iter().map(|value| value.name.as_str()).collect();
        p.emit(
            vec![
                sub("count", count),
                sub("values", names.join(", ")),
                call("enums", |p| {
                    for (i, id) in values.iter().enumerate() {
                        self.write_value(*id, count * VALUES_PER_INTERFACE + i, p);
                    }
                }),
                call("name_cases", |p| {
                    for value in &canonical {
                        p.emit(
                            vec![sub("name", &value.name)],
                            "case \"$name$\": return $name$;\n",
                        );
                    }
                }),
                call("number_cases", |p| {
                    for value in &canonical {
                        p.emit(
                            vec![sub("name", &value.name), sub("number", value.number)],
                            "case $number$: return $name$;\n",
                        );
                    }
                }),
            ],
            r"
            interface $classname$$count_sep$$count$ {

              $enums$

              /**
               * @param value The numeric wire value of the corresponding enum entry.
               * @return The enum associated with the given numeric wire value.
               */
              public static $classname$ forNumber$count$(int value) {
                switch (value) {
                  $number_cases$
                  default: return null;
                }
              }

              /**
               * @param name The string name of the corresponding enum entry.
               * @return The enum associated with the given string name.
               */
              public static $classname$ valueOf$count$(String name) {
                switch (name) {
                  $name_cases$
                  default: return null;
                }
              }

              public static $classname$[] values$count$() {
                return new $classname$[] {
                  $values$
                };
              }
            }
            ",
        );
    }

    fn write_value(&self, id: EnumValueId, index: usize, p: &mut Printer) {
        let value = &self.cx.pool[id];
        write_enum_value(self.cx, id, p);
        let deprecation = Context::deprecation(Some(is_deprecated(value)));
        let expression = match self.canonical_value(id) {
            Some(canonical) => {
                let position = self.values.iter().position(|other| *other == canonical);
                let interface = position.unwrap_or(0) / VALUES_PER_INTERFACE;
                let name = &self.cx.pool[canonical].name;
                format!("{}{}{interface}.{name}", self.name, self.separator)
            }
            None => format!(
                "new {}({}, {index}, \"{}\")",
                self.name, value.number, value.name
            ),
        };
        p.emit(
            vec![
                sub("name", &value.name),
                sub("number", value.number),
                sub("expression", expression),
                sub("deprecation", deprecation),
            ],
            r"
            $deprecation$
            public static final $classname$ $name$ = $expression$;
            $deprecation$
            public static final int $name$_VALUE = $number$;
            ",
        );
    }
}

fn write_verifier(p: &mut Printer) {
    p.emit(
        vec![],
        r"
        public static com.google.protobuf.Internal.EnumVerifier
            internalGetVerifier() {
          return $classname$Verifier.INSTANCE;
        }

        private static final class $classname$Verifier implements
             com.google.protobuf.Internal.EnumVerifier {
                static final com.google.protobuf.Internal.EnumVerifier
                  INSTANCE = new $classname$Verifier();
                @java.lang.Override
                public boolean isInRange(int number) {
                  return $classname$.forNumber(number) != null;
                }
              };
        ",
    );
}
