//! Repeated fields other than maps.

use super::{Accessors, Receiver};
use crate::analyzer::pool::ValueKind;
use crate::generator::{sub, Printer};
use crate::languages::rust::cpp_names::element_type_name;

impl Accessors<'_> {
    pub(super) fn repeated_methods(&self, p: &mut Printer, receiver: Receiver) {
        if self.ctx.is_cpp() {
            self.repeated_methods_for_cpp(p, receiver);
        } else {
            self.repeated_methods_for_upb(p, receiver);
        }
    }

    fn repeated_methods_for_upb(&self, p: &mut Printer, receiver: Receiver) {
        p.emit(
            vec![],
            r"
                pub fn $field$($view_self$) -> $pb$::RepeatedView<$view_lifetime$, $Type$> {
                  unsafe {
                    self.inner.ptr().get_array_at_index(
                      $upb_mt_field_index$
                    )
                  }.map_or_else(
                      $pbr$::empty_array::<$Type$>,
                      |raw| unsafe {
                        $pb$::RepeatedView::from_raw($pbi$::Private, raw)
                      }
                    )
                }
            ",
        );
        if receiver.can_change() {
            p.emit(
                vec![],
                r#"
                    pub fn $field$_mut(&mut self) -> $pb$::RepeatedMut<'_, $Type$> {
                      unsafe {
                        let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
                          $upb_mt_field_index$,
                          self.inner.arena()
                        ).expect("alloc should not fail");
                        $pb$::RepeatedMut::from_inner(
                          $pbi$::Private,
                          $pbr$::InnerRepeatedMut::new(
                            raw_array, self.inner.arena(),
                          ),
                        )
                      }
                    }
                "#,
            );
            p.emit(
                vec![],
                r"
                    pub fn set_$raw_field_name$(&mut self, src: impl $pb$::IntoProxied<$pb$::Repeated<$Type$>>) {
                      unsafe {
                        $pbr$::message_set_repeated_field(
                          $pb$::AsMut::as_mut(self).inner,
                          $upb_mt_field_index$,
                          src);
                      }
                    }
                ",
            );
        }
    }

    fn repeated_methods_for_cpp(&self, p: &mut Printer, receiver: Receiver) {
        p.emit(
            vec![sub("getter_thunk", self.thunk("get"))],
            r"
                pub fn $field$($view_self$) -> $pb$::RepeatedView<$view_lifetime$, $Type$> {
                  unsafe {
                    $pb$::RepeatedView::from_raw(
                      $pbi$::Private,
                      $getter_thunk$(self.raw_msg()),
                    )
                  }
                }
            ",
        );
        if receiver.can_change() {
            p.emit(
                vec![sub("getter_mut_thunk", self.thunk("get_mut"))],
                r"
                    pub fn $field$_mut(&mut self) -> $pb$::RepeatedMut<'_, $Type$> {
                      unsafe {
                        $pb$::RepeatedMut::from_inner(
                          $pbi$::Private,
                          $pbr$::InnerRepeatedMut::new(
                            $getter_mut_thunk$(self.raw_msg()),
                          ),
                        )
                      }
                    }
                ",
            );
            p.emit(
                vec![sub("move_setter_thunk", self.thunk("move_set"))],
                r"
                    pub fn set_$raw_field_name$(&mut self, src: impl $pb$::IntoProxied<$pb$::Repeated<$Type$>>) {
                      // Prevent the memory from being deallocated. The setter
                      // transfers ownership of the memory to the parent message.
                      let val = std::mem::ManuallyDrop::new(src.into_proxied($pbi$::Private));
                      unsafe {
                        $move_setter_thunk$(self.raw_msg(),
                          val.inner($pbi$::Private).raw());
                      }
                    }
                ",
            );
        }
    }

    pub(super) fn repeated_extern_c(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r"
                fn $getter_mut_thunk$(raw_msg: $pbr$::RawMessage) -> $pbr$::RawRepeatedField;
                fn $getter_thunk$(raw_msg: $pbr$::RawMessage) -> $pbr$::RawRepeatedField;
                fn $move_setter_thunk$(raw_msg: $pbr$::RawMessage, value: $pbr$::RawRepeatedField);
            ",
        );
    }

    pub(super) fn repeated_thunks(&self, p: &mut Printer) {
        let container = match self.field.value_kind() {
            ValueKind::String | ValueKind::Message => "google::protobuf::RepeatedPtrField",
            _ => "google::protobuf::RepeatedField",
        };
        p.emit(
            vec![
                sub("ContainerType", container),
                sub("ElementType", element_type_name(self.ctx.pool, self.field)),
            ],
            r"
                $ContainerType$<$ElementType$>* $getter_mut_thunk$(
                    $QualifiedMsg$* msg) {
                  return msg->mutable_$field$();
                }
                const $ContainerType$<$ElementType$>* $getter_thunk$(
                    const $QualifiedMsg$* msg) {
                  return &msg->$field$();
                }
                void $move_setter_thunk$(
                    $QualifiedMsg$* msg,
                    $ContainerType$<$ElementType$>* value) {
                  *msg->mutable_$field$() = std::move(*value);
                  delete value;
                }
            ",
        );
    }
}
