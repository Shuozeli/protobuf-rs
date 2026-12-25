//! Checks that strings are valid UTF-8 when they are serialized.

use crate::analyzer::pool::FieldId;
use crate::generator::{sub, Printer};

use crate::languages::cpp::context::Context;

/// Writes nothing for fields that may hold other bytes. The arguments come
/// before those that say when the check runs and for which field.
pub fn write_utf8_check(p: &mut Printer, context: &Context, field: FieldId, arguments: &str) {
    if !context.is_strict_utf8_string(field) {
        return;
    }
    p.emit(
        vec![sub("params", arguments)],
        r#"
        $pbi$::WireFormatLite::VerifyUtf8String(
            $params$ $pbi$::WireFormatLite::SERIALIZE, "$pkg.Msg.field$");
        "#,
    );
}
