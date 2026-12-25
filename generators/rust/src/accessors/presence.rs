//! Fields that can be unset.

use super::{Accessors, Receiver};
use protoc_rs_generator::{sub, Printer};

impl Accessors<'_> {
    pub(super) fn presence_methods(&self, p: &mut Printer, receiver: Receiver) {
        if self.ctx.is_cpp() {
            p.emit(
                vec![sub("hazzer_thunk", self.thunk("has"))],
                r"
                    pub fn has_$raw_field_name$($view_self$) -> bool {
                      unsafe {
                        $hazzer_thunk$(self.raw_msg())
                      }
                    }
                ",
            );
        } else {
            p.emit(
                vec![],
                r"
                    pub fn has_$raw_field_name$($view_self$) -> bool {
                      unsafe {
                        self.inner.ptr().has_field_at_index($upb_mt_field_index$)
                      }
                    }
                ",
            );
        }
        if receiver.can_change() {
            if self.ctx.is_cpp() {
                p.emit(
                    vec![sub("clearer_thunk", self.thunk("clear"))],
                    r"
                        pub fn clear_$raw_field_name$(&mut self) {
                          unsafe { $clearer_thunk$(self.raw_msg()) }
                        }",
                );
            } else {
                p.emit(
                    vec![],
                    r"
                        pub fn clear_$raw_field_name$(&mut self) {
                          unsafe {
                            self.inner.ptr().clear_field_at_index(
                              $upb_mt_field_index$
                            );
                          }
                        }",
                );
            }
        }
        if !self.is_cord() {
            let view_type = self.ctx.view_type(self.field, receiver.view_lifetime());
            p.emit(
                vec![sub("view_type", view_type)],
                r"
                    pub fn $raw_field_name$_opt($view_self$) -> $std$::option::Option<$view_type$> {
                      self.has_$raw_field_name$().then(|| self.$field$())
                    }
                ",
            );
        }
    }

    pub(super) fn presence_extern_c(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r"
                fn $hazzer_thunk$(raw_msg: $pbr$::RawMessage) -> bool;
                fn $clearer_thunk$(raw_msg: $pbr$::RawMessage);
            ",
        );
    }

    pub(super) fn presence_thunks(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r"
                bool $hazzer_thunk$($QualifiedMsg$* msg) {
                  return msg->has_$field$();
                }
                void $clearer_thunk$($QualifiedMsg$* msg) { msg->clear_$field$(); }
            ",
        );
    }
}
