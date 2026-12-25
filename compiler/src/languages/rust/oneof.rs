//! Oneofs. Each one has two enums: one with a view of the field that is set
//! and one that only says which field it is.

use crate::analyzer::pool::{Field, FieldId, OneofId};
use crate::generator::{call, sub, Printer};
use crate::languages::rust::accessors::{is_supported_field, Receiver};
use crate::languages::rust::context::Context;
use crate::languages::rust::cpp_names::qualified_message;
use crate::languages::rust::mini_descriptor::field_index;
use crate::languages::rust::names::{
    accessor_name, oneof_case_enum_name, oneof_case_name, oneof_view_name, safe_name, thunk_name,
};
use crate::schema::FieldType;

fn has_view(ctx: Context, field: FieldId) -> bool {
    is_supported_field(ctx, field) && !(ctx.is_cpp() && ctx.string_types.is_cord(ctx.pool, field))
}

/// Type for views with the lifetime of the message.
fn view_type(ctx: Context, field: &Field) -> String {
    match field.kind() {
        FieldType::Message | FieldType::Group | FieldType::Enum => {
            format!("::protobuf::View<'msg, {}>", ctx.type_path(field))
        }
        _ => ctx.view_type(field, "'msg"),
    }
}

/// Writes the enums.
pub fn generate_definition(ctx: Context, p: &mut Printer, id: OneofId) {
    let oneof = &ctx.pool[id];
    let fields = || oneof.fields.iter().map(|id| (*id, &ctx.pool[*id]));
    p.emit(
        vec![
            sub("view_enum_name", oneof_view_name(oneof)),
            call("view_fields", |p| {
                for (id, field) in fields() {
                    let mut variables = vec![
                        sub("name", oneof_case_name(field)),
                        sub("number", field.number),
                    ];
                    if has_view(ctx, id) {
                        variables.push(sub("type", view_type(ctx, field)));
                        p.emit(variables, "$name$($type$) = $number$,\n");
                    } else {
                        p.emit(
                            variables,
                            r"
                                $name$ = $number$, // Note: no payload for unsupported string type.
                            ",
                        );
                    }
                }
            }),
        ],
        r"
            #[non_exhaustive]
            #[derive(Debug, Clone, Copy)]
            #[allow(dead_code)]
            #[repr(u32)]
            pub enum $view_enum_name$<'msg> {
              $view_fields$

              not_set(std::marker::PhantomData<&'msg ()>) = 0
            }
        ",
    );
    let cases = |p: &mut Printer, template: &str| {
        for (_, field) in fields() {
            let name = sub("name", oneof_case_name(field));
            p.emit(vec![name, sub("number", field.number)], template);
        }
    };
    p.emit(
        vec![
            sub("case_enum_name", oneof_case_enum_name(oneof)),
            call("cases", |p| cases(p, "$name$ = $number$,\n")),
            call("try_from_cases", |p| {
                cases(p, "$number$ => Some($case_enum_name$::$name$),\n");
            }),
        ],
        r"
            #[repr(C)]
            #[derive(Debug, Copy, Clone, PartialEq, Eq)]
            #[non_exhaustive]
            #[allow(dead_code)]
            pub enum $case_enum_name$ {
              $cases$

              not_set = 0
            }

            impl $case_enum_name$ {
              //~ This try_from is not a TryFrom impl so that it isn't
              //~ committed to as part of our public api.
              #[allow(dead_code)]
              pub(crate) fn try_from(v: u32) -> $Option$<$case_enum_name$> {
                match v {
                  0 => Some($case_enum_name$::not_set),
                  $try_from_cases$
                  _ => None
                }
              }
            }

        ",
    );
}

pub fn generate_accessors(ctx: Context, p: &mut Printer, id: OneofId, receiver: Receiver) {
    let oneof = &ctx.pool[id];
    p.emit(
        vec![
            sub("oneof_name", safe_name(&oneof.name)),
            sub("view_lifetime", receiver.view_lifetime()),
            sub("self", receiver.view_self()),
            sub("oneof_enum_module", ctx.module_in_message(oneof.containing_type)),
            sub("view_enum_name", oneof_view_name(oneof)),
            sub("case_enum_name", oneof_case_enum_name(oneof)),
            call("view_cases", |p| {
                for id in &oneof.fields {
                    let case = sub("case", oneof_case_name(&ctx.pool[*id]));
                    if has_view(ctx, *id) {
                        let getter = safe_name(&accessor_name(ctx.pool, *id));
                        p.emit(
                            vec![case, sub("rs_getter", getter)],
                            r"
                                $oneof_enum_module$$case_enum_name$::$case$ =>
                                    $oneof_enum_module$$view_enum_name$::$case$(self.$rs_getter$()),
                            ",
                        );
                    } else {
                        p.emit(
                            vec![case],
                            r"
                                $oneof_enum_module$$case_enum_name$::$case$ =>
                                    $oneof_enum_module$$view_enum_name$::$case$,
                            ",
                        );
                    }
                }
            }),
            call("oneof_case_body", |p| {
                if ctx.is_cpp() {
                    p.emit(
                        vec![sub("case_thunk", thunk_name(&oneof.full_name, "case"))],
                        "unsafe { $case_thunk$(self.raw_msg()) }",
                    );
                } else {
                    // Any field of the oneof will do.
                    let index = field_index(ctx.pool, oneof.fields[0]);
                    p.emit(
                        vec![sub("upb_mt_field_index", index)],
                        r"
                            unsafe {
                              let field_num = <Self as $pbr$::UpbGetMessagePtr>::get_ptr(
                                  &self, $pbi$::Private)
                                  .which_oneof_field_number_by_index($upb_mt_field_index$);
                              $oneof_enum_module$$case_enum_name$::try_from(field_num).unwrap_unchecked()
                            }
                        ",
                    );
                }
            }),
        ],
        r"
            pub fn $oneof_name$($self$) -> $oneof_enum_module$$view_enum_name$<$view_lifetime$> {
              match $self$.$oneof_name$_case() {
                $view_cases$
                $oneof_enum_module$$case_enum_name$::not_set =>
                          $oneof_enum_module$$view_enum_name$::not_set(std::marker::PhantomData)
              }
            }

            pub fn $oneof_name$_case($self$) -> $oneof_enum_module$$case_enum_name$ {
              $oneof_case_body$
            }
        ",
    );
}

/// Declares the C++ function.
pub fn generate_extern_c(ctx: Context, p: &mut Printer, id: OneofId) {
    let oneof = &ctx.pool[id];
    p.emit(
        vec![
            sub(
                "oneof_enum_module",
                ctx.module_in_message(oneof.containing_type),
            ),
            sub("case_enum_rs_name", oneof_case_enum_name(oneof)),
            sub("case_thunk", thunk_name(&oneof.full_name, "case")),
        ],
        r"
            fn $case_thunk$(raw_msg: $pbr$::RawMessage) -> $oneof_enum_module$$case_enum_rs_name$;
        ",
    );
}

pub fn generate_thunk(ctx: Context, p: &mut Printer, id: OneofId) {
    let oneof = &ctx.pool[id];
    p.emit(
        vec![
            sub("oneof_name", &oneof.name),
            sub("case_enum_name", oneof_case_enum_name(oneof)),
            sub("case_thunk", thunk_name(&oneof.full_name, "case")),
            sub(
                "QualifiedMsg",
                qualified_message(ctx.pool, oneof.containing_type),
            ),
        ],
        r"
            $QualifiedMsg$::$case_enum_name$ $case_thunk$($QualifiedMsg$* msg) {
              return msg->$oneof_name$_case();
            }
        ",
    );
}
