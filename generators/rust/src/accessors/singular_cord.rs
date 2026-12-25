//! Singular `bytes` fields that the C++ code keeps as `absl::Cord`.

use super::{Accessors, Receiver};
use protoc_rs_generator::{sub, Printer};

impl Accessors<'_> {
    pub(super) fn cord_methods(&self, p: &mut Printer, receiver: Receiver) {
        p.emit(
            vec![
                sub("is_flat_thunk", self.thunk("cord_is_flat")),
                sub("borrowed_getter_thunk", self.thunk("get_cord_borrowed")),
                sub("owned_getter_thunk", self.thunk("get_cord_owned")),
            ],
            r"
                pub fn $field$($view_self$) -> $pb$::ProtoBytesCow<$view_lifetime$> {
                  let cord_is_flat = unsafe { $is_flat_thunk$(self.raw_msg()) };
                  if cord_is_flat {
                    let view = unsafe { $borrowed_getter_thunk$(self.raw_msg()) };
                    return $pb$::ProtoBytesCow::Borrowed(
                      unsafe { view.as_ref() }
                    )
                  }

                  let owned = unsafe { $owned_getter_thunk$(self.raw_msg()) };
                  let inner = unsafe { $pbr$::InnerProtoString::from_raw(owned) };

                  $pb$::ProtoBytesCow::Owned(
                    $pb$::ProtoBytes::from_inner($pbi$::Private, inner)
                  )
                }
            ",
        );
        if receiver.can_change() {
            p.emit(
                vec![sub("setter_thunk", self.thunk("set"))],
                r"
                    pub fn set_$raw_field_name$(&mut self, val: impl $pb$::IntoProxied<$Type$>) {
                      let s = val.into_proxied($pbi$::Private);
                      unsafe {
                        $setter_thunk$(
                          self.inner.raw(),
                          s.into_inner($pbi$::Private).into_raw()
                        );
                      }
                    }
                ",
            );
        }
    }

    pub(super) fn cord_extern_c(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r"
                fn $is_flat_thunk$(raw_msg: $pbr$::RawMessage) -> bool;
                fn $borrowed_getter_thunk$(raw_msg: $pbr$::RawMessage) -> $pbr$::PtrAndLen;
                fn $owned_getter_thunk$(raw_msg: $pbr$::RawMessage) -> $pbr$::CppStdString;
                fn $setter_thunk$(raw_msg: $pbr$::RawMessage, val: $pbr$::CppStdString);
            ",
        );
    }

    pub(super) fn cord_thunks(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r"
                bool $is_flat_thunk$($QualifiedMsg$* msg) {
                  const absl::Cord& cord = msg->$field$();
                  return cord.TryFlat().has_value();
                }
                ::google::protobuf::rust::PtrAndLen $borrowed_getter_thunk$($QualifiedMsg$* msg) {
                  const absl::Cord& cord = msg->$field$();
                  absl::string_view s = cord.TryFlat().value();
                  return ::google::protobuf::rust::PtrAndLen{s.data(), s.size()};
                }
                std::string* $owned_getter_thunk$($QualifiedMsg$* msg) {
                  const absl::Cord& cord = msg->$field$();
                  std::string* owned = new std::string();
                  absl::CopyCordToString(cord, owned);
                  return owned;
                }
                void $setter_thunk$($QualifiedMsg$* msg, std::string* s) {
                  msg->set_$field$(absl::Cord(std::move(*s)));
                  delete s;
                }
            ",
        );
    }
}
