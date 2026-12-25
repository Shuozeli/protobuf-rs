//! Extensions for the lite runtime.

use crate::analyzer::pool::FieldId;
use crate::generator::Printer;

use crate::languages::java::context::Context;
use crate::languages::java::extensions::write_extension;

pub fn write(cx: &Context, id: FieldId, p: &mut Printer) {
    let template = if cx.pool[id].is_repeated() {
        r"
            public static final
              com.google.protobuf.GeneratedMessageLite.GeneratedExtension<
                $containing_type$,
                $type$> $name$ = com.google.protobuf.GeneratedMessageLite
                    .newRepeatedGeneratedExtension(
                  $containing_type$.getDefaultInstance(),
                  $prototype$,
                  $enum_map$,
                  $number$,
                  com.google.protobuf.WireFormat.FieldType.$type_constant$,
                  $packed$,
                  $singular_type$.class);
        "
    } else {
        r"
            public static final
              com.google.protobuf.GeneratedMessageLite.GeneratedExtension<
                $containing_type$,
                $type$> $name$ = com.google.protobuf.GeneratedMessageLite
                    .newSingularGeneratedExtension(
                  $containing_type$.getDefaultInstance(),
                  $default$,
                  $prototype$,
                  $enum_map$,
                  $number$,
                  com.google.protobuf.WireFormat.FieldType.$type_constant$,
                  $singular_type$.class);
        "
    };
    write_extension(cx, id, template, p);
}
