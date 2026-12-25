//! Messages.

use crate::analyzer::pool::{MessageId, OneofId};
use crate::generator::{call, sub, Printer};
use crate::languages::rust::accessors::{self, Receiver};
use crate::languages::rust::context::Context;
use crate::languages::rust::cpp_names::qualified_message;
use crate::languages::rust::file::file_or_imports_have_extensions;
use crate::languages::rust::mini_descriptor::{encode_message, linked_fields, table_name};
use crate::languages::rust::names::{
    def_init_name, message_module_name, message_name, message_thunk_name,
};
use crate::languages::rust::{enums, extension, oneof};
use crate::schema::OptimizeMode;

/// The oneofs in the source, without those for `optional` fields.
fn real_oneofs(ctx: Context, id: MessageId) -> Vec<OneofId> {
    let mut oneofs = ctx.pool[id].oneofs.clone();
    oneofs.retain(|oneof| !ctx.pool.is_synthetic(*oneof));
    oneofs
}

fn has_reflection(ctx: Context) -> bool {
    let options = ctx.pool[ctx.file].settings.options.as_ref();
    let mode = options.and_then(|options| options.optimize_for);
    !ctx.options.force_lite_runtime && mode != Some(OptimizeMode::LiteRuntime)
}

/// Path to the variable with the table of a message.
fn table_path(ctx: Context, id: MessageId) -> String {
    ctx.module_of_message(id) + &table_name(&ctx.pool[id].full_name)
}

pub fn generate(ctx: Context, p: &mut Printer, id: MessageId) {
    let pool = ctx.pool;
    let message = &pool[id];
    let name = message_name(pool, id);
    if ctx.is_upb() {
        p.emit(
            vec![sub("minitable_symbol_name", table_name(&message.full_name))],
            r"
                // This variable must not be referenced except by protobuf generated
                // code.
                pub(crate) static mut $minitable_symbol_name$: $pbr$::MiniTableInitPtr =
                    $pbr$::MiniTableInitPtr($pbr$::MiniTablePtr::dangling());
            ",
        );
    }
    p.push_variables(vec![sub("Msg", &name)]);
    if !pool.is_map_entry(id) {
        generate_types(ctx, p, id);
        if ctx.is_cpp() {
            generate_extern_c(ctx, p, id);
        }
        p.print_raw("\n");
        if ctx.is_cpp() {
            generate_interoperability(ctx, p);
        }
    } else if ctx.is_upb() {
        // Entries of maps only need a table. The function for reflection
        // refers to it from the module of the file.
        p.emit(
            vec![call("upb_generated_message_trait_impls", |p| {
                generate_mini_table(ctx, p, id);
            })],
            r"
                #[allow(dead_code)]
                pub(crate) struct $Msg$;

                $upb_generated_message_trait_impls$
            ",
        );
    }
    p.pop_variables();
}

/// Writes the message, its view and its mutable reference.
fn generate_types(ctx: Context, p: &mut Printer, id: MessageId) {
    let message = &ctx.pool[id];
    let name = message_name(ctx.pool, id);
    let thunk = |operation| message_thunk_name(&message.full_name, operation);
    let debug = match ctx.is_cpp() {
        true => "::protobuf::__internal::runtime::debug_string(self.raw_msg(), f)",
        false => "write!(f, \"{}\", ::protobuf::__internal::runtime::debug_string(self))",
    };
    p.emit(
        vec![
            sub("MsgDefinition", ctx.annotated(&name, &message.path)),
            call("Msg::new", |p| {
                if ctx.is_cpp() {
                    p.emit(
                        vec![sub("new_thunk", thunk("new"))],
                        r"
                            let raw = unsafe { $new_thunk$() };
                            let inner = unsafe { $pbr$::OwnedMessageInner::<Self>::wrap_raw(raw) };
                            Self { inner }
                        ",
                    );
                } else {
                    p.emit(
                        vec![],
                        r"
                            Self { inner: $pbr$::OwnedMessageInner::<Self>::new() }
                        ",
                    );
                }
            }),
            // With upb the message is freed together with its arena.
            call("Msg::drop", |p| {
                if ctx.is_cpp() {
                    p.emit(
                        vec![],
                        r"
                            unsafe { $pbr$::proto2_rust_Message_delete(self.raw_msg()); }
                        ",
                    );
                }
            }),
            sub("Msg::debug", debug),
            call("default_instance_impl", |p| {
                if ctx.is_cpp() {
                    p.emit(
                        vec![sub("default_instance_thunk", thunk("default_instance"))],
                        r"
                            unsafe {
                              $pbr$::MessageViewInner::wrap_raw($default_instance_thunk$())
                            }
                        ",
                    );
                } else {
                    p.emit(vec![], "$pbr$::MessageViewInner::default()");
                }
            }),
            call("raw_msg", |p| {
                if ctx.is_cpp() {
                    p.emit(
                        vec![],
                        r"
                            fn raw_msg(&self) -> $pbr$::RawMessage {
                              self.inner.raw()
                            }
                        ",
                    );
                }
            }),
            call("accessor_fns", |p| {
                generate_accessors(ctx, p, id, Receiver::Owned);
            }),
            call("accessor_fns_for_views", |p| {
                generate_accessors(ctx, p, id, Receiver::View);
            }),
            call("accessor_fns_for_muts", |p| {
                generate_accessors(ctx, p, id, Receiver::Mut);
            }),
            call("into_proxied_impl", |p| {
                if ctx.is_cpp() {
                    p.emit(
                        vec![],
                        r"
                            impl<'msg> $pb$::IntoProxied<$Msg$> for $Msg$View<'msg> {
                              fn into_proxied(self, _private: $pbi$::Private) -> $Msg$ {
                                let dst = $Msg$::new();
                                unsafe { $pbr$::proto2_rust_Message_copy_from(dst.inner.raw(), self.inner.raw()) };
                                dst
                              }
                            }

                            impl<'msg> $pb$::IntoProxied<$Msg$> for $Msg$Mut<'msg> {
                              fn into_proxied(self, _private: $pbi$::Private) -> $Msg$ {
                                $pb$::IntoProxied::into_proxied($pb$::IntoView::into_view(self), _private)
                              }
                            }
                        ",
                    );
                } else {
                    p.emit(
                        vec![],
                        r"
                            impl<'msg> $pb$::IntoProxied<$Msg$> for $Msg$View<'msg> {
                              fn into_proxied(self, _private: $pbi$::Private) -> $Msg$ {
                                let mut dst = $Msg$::new();
                                assert!(unsafe {
                                  dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
                                });
                                dst
                              }
                            }

                            impl<'msg> $pb$::IntoProxied<$Msg$> for $Msg$Mut<'msg> {
                              fn into_proxied(self, _private: $pbi$::Private) -> $Msg$ {
                                $pb$::IntoProxied::into_proxied($pb$::IntoView::into_view(self), _private)
                              }
                            }
                        ",
                    );
                }
            }),
            call("type_conversions_impl", |p| {
                if ctx.is_cpp() {
                    p.emit(
                        vec![],
                        r"
                            impl $pbr$::CppMapTypeConversions for $Msg$ {
                                fn get_prototype() -> $pbr$::FfiMapValue {
                                    $pbr$::FfiMapValue::make_message(<$Msg$View as $std$::default::Default>::default().raw_msg())
                                }

                                fn to_map_value(self) -> $pbr$::FfiMapValue {
                                    $pbr$::FfiMapValue::make_message(std::mem::ManuallyDrop::new(self).raw_msg())
                                }

                                unsafe fn from_map_value<'b>(value: $pbr$::FfiMapValue) -> $Msg$View<'b> {
                                    debug_assert_eq!(value.tag, $pbr$::FfiMapValueTag::Message);
                                    unsafe { $pbr$::MessageViewInner::wrap_raw(value.val.m).into() }
                                }

                                unsafe fn mut_from_map_value<'b>(value: $pbr$::FfiMapValue) -> $Msg$Mut<'b> {
                                    debug_assert_eq!(value.tag, $pbr$::FfiMapValueTag::Message);
                                    let inner = unsafe { $pbr$::MessageMutInner::wrap_raw(value.val.m) };
                                    $Msg$Mut { inner }
                                }
                            }
                        ",
                    );
                }
                p.emit(
                    vec![],
                    r"
                        impl $pbi$::EntityType for $Msg$ {
                            type Tag = $pbi$::entity_tag::MessageTag;
                        }

                        impl<'msg> $pbi$::EntityType for $Msg$View<'msg> {
                            type Tag = $pbi$::entity_tag::ViewProxyTag;
                        }

                        impl<'msg> $pbi$::EntityType for $Msg$Mut<'msg> {
                            type Tag = $pbi$::entity_tag::MutProxyTag;
                        }
                    ",
                );
            }),
            call("generated_message_trait_impls", |p| {
                if ctx.is_cpp() {
                    p.emit(
                        vec![],
                        r"
                            unsafe impl $pbr$::CppGetRawMessageMut for $Msg$Mut<'_> {
                              fn get_raw_message_mut(&mut self, _private: $pbi$::Private) -> $pbr$::RawMessage {
                                self.inner.raw()
                              }
                            }

                            unsafe impl $pbr$::CppGetRawMessage for $Msg$View<'_> {
                              fn get_raw_message(&self, _private: $pbi$::Private) -> $pbr$::RawMessage {
                                self.inner.raw()
                              }
                            }
                        ",
                    );
                } else {
                    generate_mini_table(ctx, p, id);
                    generate_upb_traits(ctx, p, id);
                }
            }),
            call("nested_in_msg", |p| generate_nested(ctx, p, id)),
        ],
        r"
            #[allow(non_camel_case_types)]
            pub struct $MsgDefinition$ {
              inner: $pbr$::OwnedMessageInner<$Msg$>
            }

            impl $pb$::Message for $Msg$ {
              type MessageView<'msg> = $Msg$View<'msg>;
              type MessageMut<'msg> = $Msg$Mut<'msg>;
            }

            impl $std$::default::Default for $Msg$ {
              fn default() -> Self {
                Self::new()
              }
            }

            impl $std$::fmt::Debug for $Msg$ {
              fn fmt(&self, f: &mut $std$::fmt::Formatter<'_>) -> $std$::fmt::Result {
                $Msg::debug$
              }
            }

            // SAFETY:
            // - `$Msg$` is `Sync` because it does not implement interior mutability.
            //    Neither does `$Msg$Mut`.
            unsafe impl $std$::marker::Sync for $Msg$ {}

            // SAFETY:
            // - `$Msg$` is `Send` because it uniquely owns its arena and does
            //   not use thread-local data.
            unsafe impl $std$::marker::Send for $Msg$ {}

            impl $pb$::Proxied for $Msg$ {
              type View<'msg> = $Msg$View<'msg>;
            }

            impl $pbi$::SealedInternal for $Msg$ {}

            impl $pb$::MutProxied for $Msg$ {
              type Mut<'msg> = $Msg$Mut<'msg>;
            }

            #[derive(Copy, Clone)]
            #[allow(dead_code)]
            pub struct $Msg$View<'msg> {
              inner: $pbr$::MessageViewInner<'msg, $Msg$>,
            }

            impl<'msg> $pbi$::SealedInternal for $Msg$View<'msg> {}

            impl<'msg> $pb$::MessageView<'msg> for $Msg$View<'msg> {
              type Message = $Msg$;
            }

            impl $std$::fmt::Debug for $Msg$View<'_> {
              fn fmt(&self, f: &mut $std$::fmt::Formatter<'_>) -> $std$::fmt::Result {
                $Msg::debug$
              }
            }

            impl $std$::default::Default for $Msg$View<'_> {
              fn default() -> $Msg$View<'static> {
                $default_instance_impl$.into()
              }
            }

            impl<'msg> From<$pbr$::MessageViewInner<'msg, $Msg$>> for $Msg$View<'msg> {
              fn from(inner: $pbr$::MessageViewInner<'msg, $Msg$>) -> Self {
                Self { inner }
              }
            }

            #[allow(dead_code)]
            impl<'msg> $Msg$View<'msg> {
              $raw_msg$

              pub fn to_owned(&self) -> $Msg$ {
                $pb$::IntoProxied::into_proxied(*self, $pbi$::Private)
              }

              $accessor_fns_for_views$
            }

            // SAFETY:
            // - `$Msg$View` is `Sync` because it does not support mutation.
            unsafe impl $std$::marker::Sync for $Msg$View<'_> {}

            // SAFETY:
            // - `$Msg$View` is `Send` because while its alive a `$Msg$Mut` cannot.
            // - `$Msg$View` does not use thread-local data.
            unsafe impl $std$::marker::Send for $Msg$View<'_> {}

            impl<'msg> $pb$::AsView for $Msg$View<'msg> {
              type Proxied = $Msg$;
              fn as_view(&self) -> $pb$::View<'msg, $Msg$> {
                *self
              }
            }

            impl<'msg> $pb$::IntoView<'msg> for $Msg$View<'msg> {
              fn into_view<'shorter>(self) -> $Msg$View<'shorter>
              where
                  'msg: 'shorter {
                self
              }
            }

            $into_proxied_impl$

            $type_conversions_impl$

            #[allow(dead_code)]
            #[allow(non_camel_case_types)]
            pub struct $Msg$Mut<'msg> {
              inner: $pbr$::MessageMutInner<'msg, $Msg$>,
            }

            impl<'msg> $pbi$::SealedInternal for $Msg$Mut<'msg> {}

            impl<'msg> $pb$::MessageMut<'msg> for $Msg$Mut<'msg> {
              type Message = $Msg$;
            }

            impl $std$::fmt::Debug for $Msg$Mut<'_> {
              fn fmt(&self, f: &mut $std$::fmt::Formatter<'_>) -> $std$::fmt::Result {
                $Msg::debug$
              }
            }

            impl<'msg> From<$pbr$::MessageMutInner<'msg, $Msg$>> for $Msg$Mut<'msg> {
              fn from(inner: $pbr$::MessageMutInner<'msg, $Msg$>) -> Self {
                Self { inner }
              }
            }

            #[allow(dead_code)]
            impl<'msg> $Msg$Mut<'msg> {
              $raw_msg$

              #[doc(hidden)]
              pub fn as_message_mut_inner(&mut self, _private: $pbi$::Private)
                -> $pbr$::MessageMutInner<'msg, $Msg$> {
                self.inner.reborrow()
              }

              pub fn to_owned(&self) -> $Msg$ {
                $pb$::AsView::as_view(self).to_owned()
              }

              $accessor_fns_for_muts$
            }

            //~ Note that upb Arenas are not threadsafe but we mark `$Msg$Mut` as
            //~ both Send and Sync.
            //~ We currently ensure safety by designing the API to ensure that no two
            //~ threads can hold a reference to MsgMuts with the same arena.
            // SAFETY:
            // - `$Msg$Mut` does not perform any shared mutation.
            unsafe impl $std$::marker::Send for $Msg$Mut<'_> {}

            // SAFETY:
            // - `$Msg$Mut` does not perform any shared mutation.
            unsafe impl $std$::marker::Sync for $Msg$Mut<'_> {}

            impl<'msg> $pb$::AsView for $Msg$Mut<'msg> {
              type Proxied = $Msg$;
              fn as_view(&self) -> $pb$::View<'_, $Msg$> {
                self.inner.as_view().into()
              }
            }

            impl<'msg> $pb$::IntoView<'msg> for $Msg$Mut<'msg> {
              fn into_view<'shorter>(self) -> $pb$::View<'shorter, $Msg$>
              where
                  'msg: 'shorter {
                self.inner.as_view().into()
              }
            }

            impl<'msg> $pb$::AsMut for $Msg$Mut<'msg> {
              type MutProxied = $Msg$;
              fn as_mut(&mut self) -> $Msg$Mut<'_> {
                self.inner.reborrow().into()
              }
            }

            impl<'msg> $pb$::IntoMut<'msg> for $Msg$Mut<'msg> {
              fn into_mut<'shorter>(self) -> $Msg$Mut<'shorter>
              where
                  'msg: 'shorter {
                self
              }
            }

            #[allow(dead_code)]
            impl $Msg$ {
              pub fn new() -> Self {
                $Msg::new$
              }

              $raw_msg$

              #[doc(hidden)]
              pub fn as_message_mut_inner(&mut self, _private: $pbi$::Private) -> $pbr$::MessageMutInner<'_, $Msg$> {
                $pbr$::MessageMutInner::mut_of_owned(&mut self.inner)
              }

              pub fn as_view(&self) -> $Msg$View<'_> {
                $pbr$::MessageViewInner::view_of_owned(&self.inner).into()
              }

              pub fn as_mut(&mut self) -> $Msg$Mut<'_> {
                $pbr$::MessageMutInner::mut_of_owned(&mut self.inner).into()
              }

              $accessor_fns$
            }  // impl $Msg$

            //~ We implement drop unconditionally, so that `$Msg$: Drop` regardless
            //~ of kernel.
            impl $std$::ops::Drop for $Msg$ {
              #[inline]
              fn drop(&mut self) {
                $Msg::drop$
              }
            }

            impl $std$::clone::Clone for $Msg$ {
              fn clone(&self) -> Self {
                self.as_view().to_owned()
              }
            }

            impl $pb$::AsView for $Msg$ {
              type Proxied = Self;
              fn as_view(&self) -> $Msg$View<'_> {
                self.as_view()
              }
            }

            impl $pb$::AsMut for $Msg$ {
              type MutProxied = Self;
              fn as_mut(&mut self) -> $Msg$Mut<'_> {
                self.as_mut()
              }
            }

            $generated_message_trait_impls$

            $nested_in_msg$
        ",
    );
}

fn generate_accessors(ctx: Context, p: &mut Printer, id: MessageId, receiver: Receiver) {
    for field in &ctx.pool[id].fields {
        accessors::generate_methods(ctx, p, *field, receiver);
    }
    for id in real_oneofs(ctx, id) {
        oneof::generate_accessors(ctx, p, id, receiver);
    }
}

/// Writes the module with the types that belong to a message, if it has any.
fn generate_nested(ctx: Context, p: &mut Printer, id: MessageId) {
    let message = &ctx.pool[id];
    let oneofs = real_oneofs(ctx, id);
    if message.nested.is_empty()
        && message.enums.is_empty()
        && message.extensions.is_empty()
        && oneofs.is_empty()
    {
        return;
    }
    let ctx = ctx.in_nested_module();
    let module = message_module_name(&message.name);
    p.emit(vec![sub("mod_name", &module)], "pub mod $mod_name$ {");
    p.emit(
        vec![
            call("nested_msgs", |p| {
                for nested in &message.nested {
                    generate(ctx, p, *nested);
                }
            }),
            call("nested_enums", |p| {
                for id in &message.enums {
                    enums::generate(ctx, p, *id);
                }
            }),
            call("oneofs", |p| {
                for id in &oneofs {
                    oneof::generate_definition(ctx, p, *id);
                }
            }),
        ],
        r"
            $nested_msgs$
            $nested_enums$

            $oneofs$
        ",
    );
    p.emit(vec![sub("mod_name", &module)], "}  // pub mod $mod_name$");
}

/// Writes the table that tells the upb runtime about the fields. Messages that
/// refer to each other are set up together by the first of them.
fn generate_mini_table(ctx: Context, p: &mut Printer, id: MessageId) {
    let component = ctx.cycles.component(id);
    let first = component[0];
    p.emit(
        vec![
            call("mini_table_impl", |p| {
                if first != id {
                    p.emit(
                        vec![sub("representative", ctx.message_path(first))],
                        "<$representative$ as $pbr$::AssociatedMiniTable>::mini_table();\n",
                    );
                    return;
                }
                for member in component {
                    p.emit(
                        vec![
                            sub("minitable_symbol_name", table_path(ctx, *member)),
                            sub("mini_descriptor", encode_message(ctx.pool, *member)),
                        ],
                        r#"
                            $minitable_symbol_name$.0 =
                                $pbr$::build_mini_table("$mini_descriptor$");
                        "#,
                    );
                }
                for member in component {
                    generate_linking(ctx, p, *member);
                }
            }),
            sub("minitable_symbol_name", table_path(ctx, id)),
        ],
        r"
            unsafe impl $pbr$::AssociatedMiniTable for $Msg$ {
              fn mini_table() -> $pbr$::MiniTablePtr {
                static ONCE_LOCK: $std$::sync::OnceLock<$pbr$::MiniTableInitPtr> =
                    $std$::sync::OnceLock::new();
                unsafe {
                  ONCE_LOCK.get_or_init(|| {
                    $mini_table_impl$
                    $pbr$::MiniTableInitPtr($minitable_symbol_name$.0)
                  }).0
                }
              }
            }
        ",
    );
}

/// Connects the table of a message with those of the types of its fields.
fn generate_linking(ctx: Context, p: &mut Printer, id: MessageId) {
    let (messages, enums) = linked_fields(ctx.pool, id);
    let component = ctx.cycles.component(id);
    p.emit(
        vec![
            call("submessages", |p| {
                for message in &messages {
                    if component.contains(message) {
                        p.emit(
                            vec![sub("minitable_symbol_name", table_path(ctx, *message))],
                            "$minitable_symbol_name$.0,\n",
                        );
                    } else {
                        p.emit(
                            vec![sub("name", ctx.message_path(*message))],
                            "<$name$ as $pbr$::AssociatedMiniTable>::mini_table(),\n",
                        );
                    }
                }
            }),
            call("subenums", |p| {
                for id in &enums {
                    p.emit(
                        vec![sub("name", ctx.enum_path(*id))],
                        "<$name$ as $pbr$::AssociatedMiniTableEnum>::mini_table(),\n",
                    );
                }
            }),
            sub("minitable_symbol_name", table_path(ctx, id)),
        ],
        r"
            $pbr$::link_mini_table(
                $minitable_symbol_name$.0, &[$submessages$], &[$subenums$]);
        ",
    );
}

fn generate_upb_traits(ctx: Context, p: &mut Printer, id: MessageId) {
    if !ctx.options.strip_nonfunctional_codegen
        && has_reflection(ctx)
        && !file_or_imports_have_extensions(ctx.pool, ctx.file)
    {
        let def_init = ctx.module_of_file(ctx.file) + &def_init_name(&ctx.pool[ctx.file]);
        p.emit(
            vec![
                sub("full_name", &ctx.pool[id].full_name),
                sub("def_init", def_init),
            ],
            r#"
                unsafe impl $pbr$::UpbWithReflection for $Msg$ {
                  const FULL_NAME: &'static str = "$full_name$";
                  fn def_init() -> $pbr$::DefPoolInit {
                    $def_init$($pbi$::Private)
                  }
                  fn message_def_cached() -> &'static $pbr$::MessageDefCached {
                    static CACHED: $pbr$::MessageDefCached =
                        $pbr$::MessageDefCached::new();
                    &CACHED
                  }
                }
                impl $pb$::WithReflection for $Msg$ {}
            "#,
        );
    }
    p.emit(
        vec![],
        r"
            unsafe impl $pbr$::UpbGetArena for $Msg$ {
              fn get_arena(&mut self, _private: $pbi$::Private) -> &$pbr$::Arena {
                self.inner.arena()
              }
            }

            unsafe impl $pbr$::UpbGetMessagePtrMut for $Msg$ {
              type Msg = $Msg$;
              fn get_ptr_mut(&mut self, _private: $pbi$::Private) -> $pbr$::MessagePtr<$Msg$> {
                self.inner.ptr_mut()
              }
            }
            unsafe impl $pbr$::UpbGetMessagePtr for $Msg$ {
              type Msg = $Msg$;
              fn get_ptr(&self, _private: $pbi$::Private) -> $pbr$::MessagePtr<$Msg$> {
                self.inner.ptr()
              }
            }
            unsafe impl $pbr$::UpbGetMessagePtrMut for $Msg$Mut<'_> {
              type Msg = $Msg$;
              fn get_ptr_mut(&mut self, _private: $pbi$::Private) -> $pbr$::MessagePtr<$Msg$> {
                self.inner.ptr_mut()
              }
            }
            unsafe impl $pbr$::UpbGetMessagePtr for $Msg$Mut<'_> {
              type Msg = $Msg$;
              fn get_ptr(&self, _private: $pbi$::Private) -> $pbr$::MessagePtr<$Msg$> {
                self.inner.ptr()
              }
            }
            unsafe impl $pbr$::UpbGetMessagePtr for $Msg$View<'_> {
              type Msg = $Msg$;
              fn get_ptr(&self, _private: $pbi$::Private) -> $pbr$::MessagePtr<$Msg$> {
                self.inner.ptr()
              }
            }

            unsafe impl $pbr$::UpbGetArena for $Msg$Mut<'_> {
              fn get_arena(&mut self, _private: $pbi$::Private) -> &$pbr$::Arena {
                self.inner.arena()
              }
            }
        ",
    );
}

/// Declares the C++ functions for a message.
fn generate_extern_c(ctx: Context, p: &mut Printer, id: MessageId) {
    let message = &ctx.pool[id];
    let thunk = |operation| message_thunk_name(&message.full_name, operation);
    p.emit(
        vec![
            sub("new_thunk", thunk("new")),
            sub("default_instance_thunk", thunk("default_instance")),
            call("message_externs", |p| {
                p.emit(
                    vec![],
                    r"
                        fn $new_thunk$() -> $pbr$::RawMessage;
                        fn $default_instance_thunk$() -> $pbr$::RawMessage;
                    ",
                );
            }),
            call("accessor_externs", |p| {
                for field in &message.fields {
                    accessors::generate_extern_c(ctx, p, *field);
                }
            }),
            call("oneof_externs", |p| {
                for id in real_oneofs(ctx, id) {
                    oneof::generate_extern_c(ctx, p, id);
                }
            }),
        ],
        r#"
            unsafe extern "C" {
              $message_externs$
              $accessor_externs$
              $oneof_externs$
            }
        "#,
    );
}

/// Writes conversions from and to messages of the C++ runtime.
fn generate_interoperability(ctx: Context, p: &mut Printer) {
    p.emit(
        vec![],
        r"
            impl<'a> $Msg$Mut<'a> {
              pub unsafe fn __unstable_wrap_cpp_grant_permission_to_break(
                  msg: &'a mut *mut $std$::ffi::c_void) -> Self {
                let raw = $pbr$::RawMessage::new(*msg as *mut _).unwrap();
                let inner = unsafe { $pbr$::MessageMutInner::wrap_raw(raw) };
                Self { inner }
              }
              pub fn __unstable_cpp_repr_grant_permission_to_break(self) -> *mut $std$::ffi::c_void {
                self.raw_msg().as_ptr() as *mut _
              }
            }

            impl<'a> $Msg$View<'a> {
              pub fn __unstable_wrap_cpp_grant_permission_to_break(
                msg: &'a *const $std$::ffi::c_void) -> Self {
                let raw = $pbr$::RawMessage::new(*msg as *mut _).unwrap();
                let inner = unsafe { $pbr$::MessageViewInner::wrap_raw(raw) };
                inner.into()
              }
              pub fn __unstable_cpp_repr_grant_permission_to_break(self) -> *const $std$::ffi::c_void {
                self.inner.raw().as_ptr() as *const _
              }
            }

            impl $pb$::OwnedMessageInterop for $Msg$ {
              unsafe fn __unstable_take_ownership_of_raw_message(msg: *mut $std$::ffi::c_void) -> Self {
                let raw = $pbr$::RawMessage::new(msg as *mut _).unwrap();
                let inner = unsafe { $pbr$::OwnedMessageInner::<$Msg$>::wrap_raw(raw) };
                Self { inner }
              }

              fn __unstable_leak_raw_message(self) -> *mut $std$::ffi::c_void {
                let s = $std$::mem::ManuallyDrop::new(self);
                s.raw_msg().as_ptr() as *mut _
              }
            }

            impl<'a> $pb$::MessageViewInterop<'a> for $Msg$View<'a> {
              unsafe fn __unstable_wrap_raw_message(
                msg: &'a *const $std$::ffi::c_void) -> Self {
                let raw = $pbr$::RawMessage::new(*msg as *mut _).unwrap();
                let inner = unsafe { $pbr$::MessageViewInner::wrap_raw(raw) };
                inner.into()
              }
              unsafe fn __unstable_wrap_raw_message_unchecked_lifetime(
                msg: *const $std$::ffi::c_void) -> Self {
                let raw = $pbr$::RawMessage::new(msg as *mut _).unwrap();
                let inner = unsafe { $pbr$::MessageViewInner::wrap_raw(raw) };
                inner.into()
              }
              fn __unstable_as_raw_message(&self) -> *const $std$::ffi::c_void {
                self.inner.raw().as_ptr() as *const _
              }
            }
        ",
    );
    if has_reflection(ctx) {
        p.emit(
            vec![],
            r"
                impl $pb$::MessageDescriptorInterop for $Msg$ {
                  fn __unstable_get_descriptor() -> *const $std$::ffi::c_void {
                    unsafe { $pbr$::proto2_rust_Message_get_descriptor(<$Msg$View as $std$::default::Default>::default().raw_msg()) }
                  }
                }
                impl $pb$::WithReflection for $Msg$ {}
            ",
        );
    }
}

/// Writes the C++ functions for a message and the messages in it.
pub fn generate_thunks(ctx: Context, p: &mut Printer, id: MessageId) {
    if ctx.pool.is_map_entry(id) {
        return;
    }
    let message = &ctx.pool[id];
    let thunk = |operation| message_thunk_name(&message.full_name, operation);
    p.emit(vec![], "extern \"C\" {\n");
    p.emit(
        vec![
            sub("QualifiedMsg", qualified_message(ctx.pool, id)),
            sub("new_thunk", thunk("new")),
            sub("default_instance_thunk", thunk("default_instance")),
        ],
        r"
            void* $new_thunk$() { return new $QualifiedMsg$(); }

            const google::protobuf::MessageLite* $default_instance_thunk$() {
              return &$QualifiedMsg$::default_instance();
            }
        ",
    );
    for field in &message.fields {
        accessors::generate_thunks(ctx, p, *field);
    }
    for id in real_oneofs(ctx, id) {
        oneof::generate_thunk(ctx, p, id);
    }
    for id in &message.extensions {
        extension::generate_thunks(ctx, p, *id);
    }
    p.emit(vec![], "}  //extern \"C\"\n");
    for nested in &message.nested {
        generate_thunks(ctx, p, *nested);
    }
}
