//! Singular messages and groups.

use super::{Accessors, Receiver};
use crate::generator::{call, sub, Printer};
use crate::languages::rust::cpp_names::type_name;

impl Accessors<'_> {
    pub(super) fn message_methods(&self, p: &mut Printer, receiver: Receiver) {
        let is_cpp = self.ctx.is_cpp();
        p.emit(
            vec![
                sub("getter_thunk", self.thunk("get")),
                call("getter_body", |p| {
                    if is_cpp {
                        p.emit(
                            vec![],
                            r"
                                //~ For C++ kernel, getters automatically return the
                                //~ default_instance if the field is unset.
                                let submsg = unsafe { $getter_thunk$(self.raw_msg()) };
                                let inner = unsafe { $pbr$::MessageViewInner::wrap_raw(submsg) };
                                inner.into()
                            ",
                        );
                    } else {
                        p.emit(
                            vec![],
                            r"
                                let submsg = unsafe {
                                  self.inner.ptr().get_message_at_index($upb_mt_field_index$)
                                };
                                //~ For upb, getters return null if the field is unset, so we need
                                //~ to check for null and return the default instance manually.
                                //~ Note that a nullptr received from upb manifests as Option::None
                                submsg
                                    .map(|ptr| unsafe { $pbr$::MessageViewInner::wrap(ptr).into() })
                                   .unwrap_or($Type$View::default())
                            ",
                        );
                    }
                }),
            ],
            r"
                pub fn $field$($view_self$) -> $Type$View<$view_lifetime$> {
                  $getter_body$
                }
            ",
        );
        if !receiver.can_change() {
            return;
        }
        p.emit(
            vec![
                sub("getter_mut_thunk", self.thunk("get_mut")),
                call("getter_mut_body", |p| {
                    if is_cpp {
                        p.emit(
                            vec![],
                            r"
                                let raw_msg = unsafe { $getter_mut_thunk$(self.raw_msg()) };
                                $pbr$::MessageMutInner::from_parent(
                                    self.as_message_mut_inner($pbi$::Private),
                                    raw_msg
                                ).into()
                            ",
                        );
                    } else {
                        p.emit(
                            vec![],
                            r"
                                let ptr = unsafe {
                                  self.inner.ptr_mut().get_or_create_mutable_message_at_index(
                                    $upb_mt_field_index$, self.inner.arena()
                                  ).unwrap()
                                };
                                $pbr$::MessageMutInner::from_parent(
                                    self.as_message_mut_inner($pbi$::Private),
                                    ptr
                                ).into()
                            ",
                        );
                    }
                }),
            ],
            r"
                  pub fn $raw_field_name$_mut(&mut self) -> $Type$Mut<'_> {
                     $getter_mut_body$
                }",
        );
        p.emit(
            vec![
                sub("setter_thunk", self.thunk("set")),
                call("setter_body", |p| {
                    if is_cpp {
                        p.emit(
                            vec![],
                            r"
                                let mut val = val.into_proxied($pbi$::Private);
                                unsafe {
                                  $setter_thunk$(
                                    self.inner.raw(),
                                    $pbr$::CppGetRawMessageMut::get_raw_message_mut(&mut val, $pbi$::Private));
                                }
                                // Prevent the memory from being deallocated. The setter
                                // transfers ownership of the memory to the parent message.
                                let _ = std::mem::ManuallyDrop::new(val);
                            ",
                        );
                    } else {
                        p.emit(
                            vec![],
                            r"
                                unsafe {
                                  $pbr$::message_set_sub_message(
                                    $pb$::AsMut::as_mut(self).inner,
                                    $upb_mt_field_index$,
                                    val
                                  );
                                }
                            ",
                        );
                    }
                }),
            ],
            r"
                pub fn set_$raw_field_name$(&mut self,
                  val: impl $pb$::IntoProxied<$Type$>) {

                  $setter_body$
                }
            ",
        );
    }

    pub(super) fn message_extern_c(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r"
                fn $getter_thunk$(raw_msg: $pbr$::RawMessage) -> $pbr$::RawMessage;
                fn $getter_mut_thunk$(raw_msg: $pbr$::RawMessage)
                   -> $pbr$::RawMessage;
                fn $setter_thunk$(raw_msg: $pbr$::RawMessage,
                                  field_msg: $pbr$::RawMessage);
            ",
        );
    }

    pub(super) fn message_thunks(&self, p: &mut Printer) {
        p.emit(
            vec![sub("FieldMsg", type_name(self.ctx.pool, self.field))],
            r"
                const void* $getter_thunk$(const $QualifiedMsg$* msg) {
                  return static_cast<const void*>(&msg->$field$());
                }
                void* $getter_mut_thunk$($QualifiedMsg$* msg) {
                  return static_cast<void*>(msg->mutable_$field$());
                }
                void $setter_thunk$($QualifiedMsg$* msg, $FieldMsg$* sub_msg) {
                  msg->set_allocated_$field$(sub_msg);
                }
            ",
        );
    }
}
