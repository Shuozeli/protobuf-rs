//! Singular numbers, bools and enums.

use super::{Accessors, Receiver};
use crate::analyzer::pool::ValueKind;
use crate::generator::{sub, Printer};
use crate::languages::rust::cpp_names::type_name;

impl Accessors<'_> {
    pub(super) fn scalar_methods(&self, p: &mut Printer, receiver: Receiver) {
        // The runtime handles enums as numbers.
        let runtime_type = match self.field.value_kind() {
            ValueKind::Enum => "i32".to_string(),
            _ => self.ctx.type_path(self.field),
        };
        let getter_name = sub("getter_fn_name", self.getter_name());
        if self.ctx.is_cpp() {
            p.emit(
                vec![getter_name, sub("getter_thunk", self.thunk("get"))],
                r"
                    pub fn $getter_fn_name$($view_self$) -> $Type$ {
                      unsafe { $getter_thunk$(self.raw_msg()) }
                    }
                ",
            );
        } else {
            p.emit(
                vec![
                    getter_name,
                    sub("type_name", &runtime_type),
                    sub("default_value", self.default_value()),
                ],
                r"
                    pub fn $getter_fn_name$($view_self$) -> $Type$ {
                      unsafe {
                        // TODO: b/361751487: This .into() and .try_into() is only
                        // here for the enum<->i32 case, we should avoid it for
                        // other primitives where the types naturally match
                        // perfectly (and do an unchecked conversion for
                        // i32->enum types, since even for closed enums we trust
                        // upb to only return one of the named values).
                        self.inner.ptr().get_$type_name$_at_index(
                          $upb_mt_field_index$, ($default_value$).into()
                        ).try_into().unwrap()
                      }
                    }
                ",
            );
        }
        if !receiver.can_change() {
            return;
        }
        let setter_name = sub("setter_fn_name", self.setter_name());
        if self.ctx.is_cpp() {
            p.emit(
                vec![setter_name, sub("setter_thunk", self.thunk("set"))],
                r"
                    pub fn $setter_fn_name$(&mut self, val: $Type$) {
                      unsafe { $setter_thunk$(self.raw_msg(), val) }
                    }
                ",
            );
        } else {
            p.emit(
                vec![setter_name, sub("type_name", &runtime_type)],
                r"
                    pub fn $setter_fn_name$(&mut self, val: $Type$) {
                      unsafe {
                        // TODO: b/361751487: This .into() is only here
                        // here for the enum<->i32 case, we should avoid it for
                        // other primitives where the types naturally match
                        //perfectly.
                        self.inner.ptr_mut().set_base_field_$type_name$_at_index(
                          $upb_mt_field_index$, val.into()
                        )
                      }
                    }
                ",
            );
        }
    }

    pub(super) fn scalar_extern_c(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r"
                fn $getter_thunk$(raw_msg: $pbr$::RawMessage) -> $Type$;
                fn $setter_thunk$(raw_msg: $pbr$::RawMessage, val: $Type$);
            ",
        );
    }

    pub(super) fn scalar_thunks(&self, p: &mut Printer) {
        p.emit(
            vec![sub("Scalar", type_name(self.ctx.pool, self.field))],
            r"
                $Scalar$ $getter_thunk$(const $QualifiedMsg$* msg) {
                  return msg->$field$();
                }
                void $setter_thunk$($QualifiedMsg$* msg, $Scalar$ val) {
                  msg->set_$field$(val);
                }
            ",
        );
    }
}
