//! Enums for the lite runtime.

use crate::analyzer::pool::EnumId;
use crate::generator::Printer;

use crate::languages::java::context::Context;
use crate::languages::java::doc_comment::{write_enum, write_enum_value};
use crate::languages::java::enums::{deprecation, is_deprecated, JavaEnum};
use crate::languages::java::headers::GENERATED_ANNOTATION;
use crate::languages::java::template::Template;
use crate::languages::java::variables::Variables;
use crate::languages::java::{features, large_enum};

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
    let mut variables = Variables::default();
    variables.add("classname", &java_enum.node.name);
    variables.add("full_name", &java_enum.node.full_name);
    variables.add("deprecation", deprecation(java_enum.node));
    variables.with(p, |p| {
        p.write(
            r"
                $deprecation$public enum $classname$
                    implements com.google.protobuf.Internal.EnumLite {
            ",
        );
        p.with_indent(|p| write_members(cx, &java_enum, p));
        p.write("}\n\n");
    });
}

fn write_members(cx: &Context, java_enum: &JavaEnum, p: &mut Printer) {
    let is_open = !java_enum.node.is_closed();
    for (_, id) in &java_enum.canonical {
        let value = &cx.pool[*id];
        write_enum_value(cx, *id, p);
        if is_deprecated(value) {
            p.write("@java.lang.Deprecated\n");
        }
        p.write_with(
            &[("name", &value.name), ("number", &value.number.to_string())],
            "$name$($number$),\n",
        );
    }
    if is_open {
        p.write("UNRECOGNIZED(-1),\n");
    }
    p.write(";\n\n");
    java_enum.write_constants(cx, p);
    p.write("\n@java.lang.Override\npublic final int getNumber() {\n");
    if is_open {
        p.write(
            r"
                  if (this == UNRECOGNIZED) {
                    return com.google.protobuf.Internal.throwCannotGetNumberOfUnrecognized();
                  }
            ",
        );
    }
    p.write(
        r"
              return value;
            }

            /**
             * @param value The number of the enum to look for.
             * @return The enum associated with the given number.
             * @deprecated Use {@link #forNumber(int)} instead.
             */
            @java.lang.Deprecated
            public static $classname$ valueOf(int value) {
              return forNumber(value);
            }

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
                    @java.lang.Override
                    public $classname$ findValueByNumber(int number) {
                      return $classname$.forNumber(number);
                    }
                  };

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

            private final int value;

            private $classname$(int value) {
              this.value = value;
            }

            // @@protoc_insertion_point(enum_scope:$full_name$)
        ",
    );
}
