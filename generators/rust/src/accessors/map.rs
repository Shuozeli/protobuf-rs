//! Maps.

use super::{Accessors, Receiver};
use protoc_rs_analyzer::pool::Field;
use protoc_rs_generator::{sub, Printer};

impl Accessors<'_> {
    /// The fields of the message that stands for an entry.
    fn key_and_value(&self) -> Option<(&Field, &Field)> {
        let entry = &self.ctx.pool[self.field.message_type?];
        match entry.fields.as_slice() {
            [key, value] => Some((&self.ctx.pool[*key], &self.ctx.pool[*value])),
            _ => None,
        }
    }

    pub(super) fn map_methods(&self, p: &mut Printer, receiver: Receiver) {
        let Some((key, value)) = self.key_and_value() else {
            return;
        };
        p.push_variables(vec![
            sub("Key", self.ctx.type_path(key)),
            sub("Value", self.ctx.type_path(value)),
        ]);
        if self.ctx.is_cpp() {
            self.map_methods_for_cpp(p, receiver);
        } else {
            self.map_methods_for_upb(p, receiver);
        }
        p.pop_variables();
    }

    fn map_methods_for_upb(&self, p: &mut Printer, receiver: Receiver) {
        p.emit(
            vec![],
            r"
                #[inline]
                pub fn $field$($view_self$)
                  -> $pb$::MapView<$view_lifetime$, $Key$, $Value$> {
                  unsafe {
                    <Self as $pbr$::UpbGetMessagePtr>::get_ptr(&self, $pbi$::Private)
                      .get_map_at_index($upb_mt_field_index$)
                      .map_or_else(
                        $pbr$::empty_map::<$Key$, $Value$>,
                        |raw| $pb$::MapView::from_raw($pbi$::Private, raw)
                      )
                  }
                }",
        );
        if receiver.can_change() {
            p.emit(
                vec![],
                r"
                    #[inline]
                    pub fn $field$_mut(&mut self)
                      -> $pb$::MapMut<'_, $Key$, $Value$> {
                      unsafe {
                        let raw_map = <Self as $pbr$::UpbGetMessagePtrMut>::get_ptr_mut(self, $pbi$::Private)
                          .get_or_create_mutable_map_at_index(
                            $upb_mt_field_index$, self.inner.arena()).unwrap();
                        let inner = $pbr$::InnerMapMut::new(
                          raw_map, self.inner.arena());
                        $pb$::MapMut::from_inner($pbi$::Private, inner)
                      }
                    }",
            );
            p.emit(
                vec![],
                r"
                    #[inline]
                    pub fn set_$raw_field_name$(
                        &mut self,
                        src: impl $pb$::IntoProxied<$pb$::Map<$Key$, $Value$>>) {
                      unsafe {
                        $pbr$::message_set_map_field(
                          $pb$::AsMut::as_mut(self).inner,
                          $upb_mt_field_index$,
                          src);
                      }
                    }
                ",
            );
        }
    }

    fn map_methods_for_cpp(&self, p: &mut Printer, receiver: Receiver) {
        p.emit(
            vec![sub("getter_thunk", self.thunk("get"))],
            r"
                #[inline]
                pub fn $field$($view_self$)
                  -> $pb$::MapView<$view_lifetime$, $Key$, $Value$> {
                  unsafe {
                    $pb$::MapView::from_raw($pbi$::Private,
                      $getter_thunk$(self.raw_msg()))
                  }
                }",
        );
        if receiver.can_change() {
            p.emit(
                vec![sub("getter_mut_thunk", self.thunk("get_mut"))],
                r"
                    #[inline]
                    pub fn $field$_mut(&mut self)
                      -> $pb$::MapMut<'_, $Key$, $Value$> {
                      let inner = $pbr$::InnerMapMut::new(
                        unsafe { $getter_mut_thunk$(self.raw_msg()) });
                      unsafe { $pb$::MapMut::from_inner($pbi$::Private, inner) }
                    }",
            );
            p.emit(
                vec![sub("setter_thunk", self.thunk("set"))],
                r"
                    #[inline]
                    pub fn set_$raw_field_name$(
                        &mut self,
                        src: impl $pb$::IntoProxied<$pb$::Map<$Key$, $Value$>>) {
                      let val = $std$::mem::ManuallyDrop::new(
                          src.into_proxied($pbi$::Private));
                      unsafe {
                        $setter_thunk$(
                            self.raw_msg(),
                            val.as_raw($pbi$::Private));
                      }
                    }
                ",
            );
        }
    }

    pub(super) fn map_extern_c(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r"
                fn $getter_thunk$(msg: $pbr$::RawMessage) -> $pbr$::RawMap;
                fn $getter_mut_thunk$(msg: $pbr$::RawMessage,) -> $pbr$::RawMap;
                fn $setter_thunk$(
                    raw_msg: $pbr$::RawMessage,
                    value: $pbr$::RawMap);
            ",
        );
    }

    pub(super) fn map_thunks(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r"
                const void* $getter_thunk$(const $QualifiedMsg$* msg) {
                  return &msg->$field$();
                }
                void* $getter_mut_thunk$($QualifiedMsg$* msg) { return msg->mutable_$field$(); }
                void $setter_thunk$(
                    $QualifiedMsg$* msg,
                    ::google::protobuf::internal::UntypedMapBase* value) {
                  ::google::protobuf::internal::RustMapHelper::DestructiveMove(
                      msg->mutable_$field$(), value);
                }
            ",
        );
    }
}
