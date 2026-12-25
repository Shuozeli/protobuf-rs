//! Singular `string` and `bytes` fields.

use super::{Accessors, Receiver};
use protoc_rs_generator::{call, sub, Printer};
use protoc_rs_schema::FieldType;

impl Accessors<'_> {
    pub(super) fn string_methods(&self, p: &mut Printer, receiver: Receiver) {
        let is_text = self.field.kind() == FieldType::String;
        let view = match is_text {
            true => "::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })",
            false => "unsafe { str_view.as_ref() }",
        };
        let mut variables = vec![
            sub("getter_fn_name", self.getter_name()),
            sub("transform_view", view),
        ];
        if self.ctx.is_cpp() {
            variables.push(sub("getter_thunk", self.thunk("get")));
            p.emit(
                variables,
                r"
                    pub fn $getter_fn_name$($view_self$) -> $pb$::View<$view_lifetime$, $Type$> {
                      let str_view = unsafe { $getter_thunk$(self.raw_msg()) };
                      $transform_view$
                    }",
            );
        } else {
            variables.push(sub("default_value", self.default_value()));
            p.emit(
                variables,
                r"
                    pub fn $getter_fn_name$($view_self$) -> $pb$::View<$view_lifetime$, $Type$> {
                      let str_view = unsafe {
                        self.inner.ptr().get_string_at_index(
                          $upb_mt_field_index$, ($default_value$).into()
                        )
                      };
                      $transform_view$
                    }",
            );
        }
        if receiver.can_change() {
            let string_type = if is_text { "string" } else { "bytes" };
            p.emit(
                vec![
                    sub("setter_fn_name", self.setter_name()),
                    sub("setter_thunk", self.thunk("set")),
                    sub("string_type", string_type),
                    call("setter_impl", |p| {
                        if self.ctx.is_cpp() {
                            p.emit(
                                vec![],
                                r"
                                    let s = val.into_proxied($pbi$::Private);
                                    unsafe {
                                      $setter_thunk$(
                                        self.inner.raw(),
                                        s.into_inner($pbi$::Private).into_raw()
                                      );
                                    }
                                ",
                            );
                        } else {
                            p.emit(
                                vec![],
                                r"
                                    unsafe {
                                      $pbr$::message_set_$string_type$_field(
                                        $pb$::AsMut::as_mut(self).inner,
                                        $upb_mt_field_index$,
                                        val);
                                    }
                                ",
                            );
                        }
                    }),
                ],
                r"
                    pub fn $setter_fn_name$(&mut self, val: impl $pb$::IntoProxied<$Type$>) {
                      $setter_impl$
                    }
                ",
            );
        }
    }

    pub(super) fn string_extern_c(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r"
                fn $getter_thunk$(raw_msg: $pbr$::RawMessage) -> $pbr$::PtrAndLen;
                fn $setter_thunk$(raw_msg: $pbr$::RawMessage, val: $pbr$::CppStdString);
            ",
        );
    }

    pub(super) fn string_thunks(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r"
                ::google::protobuf::rust::PtrAndLen $getter_thunk$(const $QualifiedMsg$* msg) {
                  absl::string_view val = msg->$field$();
                  return ::google::protobuf::rust::PtrAndLen{val.data(), val.size()};
                }
                void $setter_thunk$($QualifiedMsg$* msg, std::string* s) {
                  msg->set_$field$(std::move(*s));
                  delete s;
                }
            ",
        );
    }
}
