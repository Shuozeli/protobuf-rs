//! Extensions. Only the C++ functions are written for now, like in `protoc`.

use crate::analyzer::pool::FieldId;
use crate::generator::{sub, Printer};
use crate::languages::rust::context::Context;
use crate::languages::rust::cpp_names::{qualified_containing_message, qualified_extension};
use crate::languages::rust::names::thunk_name;

pub fn generate_thunks(ctx: Context, p: &mut Printer, id: FieldId) {
    let extension = &ctx.pool[id];
    let name = qualified_extension(ctx.pool, extension);
    let thunk = |operation| thunk_name(&extension.full_name, operation);
    p.emit(
        vec![
            sub("thunk_name", thunk("ExtensionPtr")),
            sub("extension_name", &name),
        ],
        r#"
            extern "C" {
            void* $thunk_name$() { return &$extension_name$; }
            }
        "#,
    );
    if extension.is_repeated() {
        p.emit(
            vec![
                sub("get_thunk", thunk("get")),
                sub("mut_thunk", thunk("get_mut")),
                sub("extension_name", &name),
                sub(
                    "extendee",
                    qualified_containing_message(ctx.pool, extension),
                ),
            ],
            r#"
                extern "C" {
                const void* $get_thunk$(const $extendee$* msg) {
                  return &msg->GetRepeatedExtension($extension_name$);
                }
                void* $mut_thunk$($extendee$* msg) {
                  return msg->MutableRepeatedExtension($extension_name$);
                }
                }
            "#,
        );
    }
}
