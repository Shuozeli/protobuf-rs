//! Enums.

use crate::analyzer::pool::EnumId;
use crate::generator::Printer;

use crate::languages::java::context::Context;
use crate::languages::java::doc_comment::{write_enum, write_enum_value};
use crate::languages::java::enums::{deprecation, is_deprecated, JavaEnum};
use crate::languages::java::headers::{write_static_version_check, GENERATED_ANNOTATION};
use crate::languages::java::template::Template;
use crate::languages::java::variables::Variables;
use crate::languages::java::{features, large_enum};

/// Java code that gets the descriptor of an enum.
pub fn descriptor_expression(cx: &Context, id: EnumId) -> String {
    let node = &cx.pool[id];
    let index = node.path.last().copied().unwrap_or(0);
    let Some(parent) = node.containing_type else {
        let file = cx.classes.file(node.file);
        return format!("{file}.getDescriptor().getEnumType({index})");
    };
    let options = cx.pool[parent].settings.options.as_ref();
    let lacks_accessor =
        options.is_some_and(|options| options.no_standard_descriptor_accessor == Some(true));
    let descriptor = if lacks_accessor {
        "getDefaultInstance().getDescriptorForType()"
    } else {
        "getDescriptor()"
    };
    let class = cx.classes.message(parent);
    format!("{class}.{descriptor}.getEnumType({index})")
}

pub fn write(cx: &Context, id: EnumId, p: &mut Printer) {
    write_enum(cx, id, p);
    if cx.classes.enum_has_own_file(id) {
        p.write(GENERATED_ANNOTATION);
    }
    if features::is_large_enum(cx.pool, id) {
        large_enum::write(cx, id, p);
        return;
    }
    let java_enum = JavaEnum::new(cx, id);
    let ordinal_is_index = java_enum
        .canonical
        .iter()
        .enumerate()
        .all(|(ordinal, (index, _))| ordinal == *index);
    let mut variables = Variables::default();
    variables.add("classname", &java_enum.node.name);
    variables.add("full_name", &java_enum.node.full_name);
    variables.add("deprecation", deprecation(java_enum.node));
    variables.add("descriptor", descriptor_expression(cx, id));
    let (index, is_unrecognized) = if ordinal_is_index {
        ("ordinal()", "this == UNRECOGNIZED")
    } else {
        ("index", "index == -1")
    };
    variables.add("index_text", index);
    variables.add("is_unrecognized", is_unrecognized);
    variables.with(p, |p| {
        p.write(
            r"
                $deprecation$public enum $classname$
                    implements com.google.protobuf.ProtocolMessageEnum {
            ",
        );
        p.with_indent(|p| write_members(cx, &java_enum, ordinal_is_index, p));
        p.write("}\n\n");
    });
}

fn write_members(cx: &Context, java_enum: &JavaEnum, ordinal_is_index: bool, p: &mut Printer) {
    let node = java_enum.node;
    let is_open = !node.is_closed();
    for (index, id) in &java_enum.canonical {
        let value = &cx.pool[*id];
        write_enum_value(cx, *id, p);
        if is_deprecated(value) {
            p.write("@java.lang.Deprecated\n");
        }
        let arguments = if ordinal_is_index {
            value.number.to_string()
        } else {
            format!("{index}, {}", value.number)
        };
        p.write_with(
            &[("name", &value.name), ("arguments", &arguments)],
            "$name$($arguments$),\n",
        );
    }
    if is_open && ordinal_is_index {
        p.write("UNRECOGNIZED(-1),\n");
    } else if is_open {
        p.write("UNRECOGNIZED(-1, -1),\n");
    }
    p.write(";\n\n");
    write_static_version_check(&node.name, p);
    java_enum.write_constants(cx, p);
    p.write("\npublic final int getNumber() {\n");
    if is_open {
        p.write(
            r#"
                  if ($is_unrecognized$) {
                    throw new java.lang.IllegalArgumentException(
                        "Can't get the number of an unknown enum value.");
                  }
            "#,
        );
    }
    p.write(
        r"
              return value;
            }

            /**
             * @param value The numeric wire value of the corresponding enum entry.
             * @return The enum associated with the given numeric wire value.
             * @deprecated Use {@link #forNumber(int)} instead.
             */
            @java.lang.Deprecated
            public static $classname$ valueOf(int value) {
              return forNumber(value);
            }

            /**
             * @param value The numeric wire value of the corresponding enum entry.
             * @return The enum associated with the given numeric wire value.
             */
            public static $classname$ forNumber(int value) {
              switch (value) {
        ",
    );
    p.with_indent(|p| p.with_indent(|p| java_enum.write_cases(cx, p)));
    p.write(
        r"
                default: return null;
              }
            }

            public static com.google.protobuf.Internal.EnumLiteMap<$classname$>
                internalGetValueMap() {
              return internalValueMap;
            }
            private static final com.google.protobuf.Internal.EnumLiteMap<
                $classname$> internalValueMap =
                  new com.google.protobuf.Internal.EnumLiteMap<$classname$>() {
                    public $classname$ findValueByNumber(int number) {
                      return $classname$.forNumber(number);
                    }
                  };

        ",
    );
    write_reflection_methods(cx, java_enum, p);
    if ordinal_is_index {
        p.write(
            r"
                private final int value;

                private $classname$(int value) {
                  this.value = value;
                }
            ",
        );
    } else {
        p.write(
            r"
                private final int index;
                private final int value;

                private $classname$(int index, int value) {
                  this.index = index;
                  this.value = value;
                }
            ",
        );
    }
    p.write("\n// @@protoc_insertion_point(enum_scope:$full_name$)\n");
}

fn write_reflection_methods(cx: &Context, java_enum: &JavaEnum, p: &mut Printer) {
    let is_open = !java_enum.node.is_closed();
    p.write(
        r"
            public final com.google.protobuf.Descriptors.EnumValueDescriptor
                getValueDescriptor() {
        ",
    );
    if is_open {
        p.write(
            r#"
                  if ($is_unrecognized$) {
                    throw new java.lang.IllegalStateException(
                        "Can't get the descriptor of an unrecognized enum value.");
                  }
            "#,
        );
    }
    p.write(
        r"
              return getDescriptor().getValue($index_text$);
            }
            public final com.google.protobuf.Descriptors.EnumDescriptor
                getDescriptorForType() {
              return getDescriptor();
            }
            public static com.google.protobuf.Descriptors.EnumDescriptor
                getDescriptor() {
              return $descriptor$;
            }

        ",
    );
    write_values_array(cx, java_enum, p);
    p.write(
        r#"
            public static $classname$ valueOf(
                com.google.protobuf.Descriptors.EnumValueDescriptor desc) {
              if (desc.getType() != getDescriptor()) {
                throw new java.lang.IllegalArgumentException(
                  "EnumValueDescriptor is not for this type.");
              }
        "#,
    );
    if is_open {
        p.write(
            r"
                  if (desc.getIndex() == -1) {
                    return UNRECOGNIZED;
                  }
            ",
        );
    }
    p.write("  return VALUES[desc.getIndex()];\n}\n\n");
}

/// Writes the array of all values, by the index of their descriptors.
fn write_values_array(cx: &Context, java_enum: &JavaEnum, p: &mut Printer) {
    if !java_enum.has_aliases() {
        p.write("private static final $classname$[] VALUES = values();\n\n");
        return;
    }
    let names = java_enum.node.values.iter();
    let names = names.map(|id| cx.pool[*id].name.clone() + ", ");
    p.write_with(
        &[("names", &names.collect::<String>())],
        r"
            private static final $classname$[] VALUES = getStaticValuesArray();
            private static $classname$[] getStaticValuesArray() {
              return new $classname$[] {
              $names$
              };
            }
        ",
    );
}
