//! Extensions.

use crate::analyzer::pool::FieldId;
use crate::generator::Printer;

use crate::languages::java::context::Context;
use crate::languages::java::extensions::write_extension;
use crate::languages::java::names::extension_name;
use crate::languages::java::template::Template;

pub fn write(cx: &Context, id: FieldId, p: &mut Printer) {
    let template = if cx.pool[id].extension_scope.is_none() {
        r"
            public static final
              com.google.protobuf.GeneratedMessage.GeneratedExtension<
                $containing_type$,
                $type$> $name$ = com.google.protobuf.GeneratedMessage
                    .newFileScopedGeneratedExtension(
                  $singular_type$.class,
                  $prototype$);
        "
    } else {
        r"
            public static final
              com.google.protobuf.GeneratedMessage.GeneratedExtension<
                $containing_type$,
                $type$> $name$ = com.google.protobuf.GeneratedMessage
                    .newMessageScopedGeneratedExtension(
                  $scope$.getDefaultInstance(),
                  $index$,
                  $singular_type$.class,
                  $prototype$);
        "
    };
    write_extension(cx, id, template, p);
}

/// Connects an extension that is not declared in a message with its
/// descriptor.
pub fn write_initialization(cx: &Context, id: FieldId, p: &mut Printer) {
    let index = cx.pool[id].index.to_string();
    p.write_with(
        &[("name", &extension_name(cx.pool, id)), ("index", &index)],
        "$name$.internalInit(descriptor.getExtension($index$));\n",
    );
}
