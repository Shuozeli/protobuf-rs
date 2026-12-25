//! `string` and `bytes`, except for cords.

use crate::generator::{call, sub, Printer};
use crate::schema::FieldType;

use super::{Base, FieldCode};
use crate::languages::cpp::field_traits::{RepeatedType, StringType};
use crate::languages::cpp::utf8_check::write_utf8_check;
use crate::languages::cpp::variable::{self, variable, Variable};

const EMPTY_STRING: &str = "::google::protobuf::internal::GetEmptyStringAlreadyInited()";

/// Whether the accessors return `string_view` instead of `string`.
fn is_view(base: &Base) -> bool {
    base.context.string_type(base.id) == Some(StringType::View)
}

/// The runtime has no cords for all fields that ask for them. These get
/// accessors for strings that are private.
fn has_unsupported_type(base: &Base) -> bool {
    base.context.declared_string_type(base.id) == StringType::Cord
}

fn write_private_accessor_note(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
        // Hidden due to unknown ctype option.
        "#,
    );
}

/// The member is an `ArenaStringPtr` or a `MicroString`.
pub struct Singular<'c> {
    base: Base<'c>,
    is_view: bool,
    is_micro_string: bool,
    is_oneof: bool,
    has_default: bool,
}

impl<'c> Singular<'c> {
    pub fn new(base: Base<'c>) -> Self {
        Self {
            base,
            is_view: is_view(&base),
            is_micro_string: base.context.is_micro_string(base.id),
            is_oneof: base.is_oneof(),
            has_default: !base.context.default_string(base.id).is_empty(),
        }
    }

    fn write_string_declarations(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            [[nodiscard]] $DEPRECATED$ const ::std::string& $name$() const;
            template <typename Arg_ = const ::std::string&, typename... Args_>
            $DEPRECATED$ void $set_name$(Arg_&& arg, Args_... args);
            $DEPRECATED$ ::std::string* $nonnull$ $mutable_name$();
            $DEPRECATED$ [[nodiscard]] ::std::string* $nullable$ $release_name$();
            $DEPRECATED$ void $set_allocated_name$(::std::string* $nullable$ value);
            "#,
        );
    }

    fn write_default_check(&self, p: &mut Printer) {
        if self.has_default && !self.is_oneof && !self.is_micro_string {
            p.emit(
                vec![],
                r#"
                if ($field_$.IsDefault()) {
                  return $default_variable_field$.get();
                }
                "#,
            );
        }
    }

    fn write_hasbit_update(&self, p: &mut Printer) {
        if self.is_oneof {
            p.emit(
                vec![],
                r#"
                if ($not_has_field$) {
                  clear_$oneof_name$();

                  set_has_$name$();
                  $field_$.InitDefault();
                }
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                $set_hasbit$;
                "#,
            );
        }
    }

    fn write_case_check(&self, p: &mut Printer) {
        if self.is_oneof {
            p.emit(
                vec![],
                r#"
                if ($not_has_field$) {
                  return $kDefaultStr$;
                }
                "#,
            );
        }
    }

    fn write_release(&self, p: &mut Printer) {
        if self.is_oneof {
            p.emit(
                vec![],
                r#"
                if ($not_has_field$) {
                  return nullptr;
                }
                clear_has_$oneof_name$();
                return $field_$.Release();
                "#,
            );
            return;
        }
        p.emit(
            vec![],
            r#"
            if (!$has_hasbit$) {
              return nullptr;
            }
            $clear_hasbit$;
            "#,
        );
        if self.has_default {
            p.emit(
                vec![],
                r#"
                return $field_$.Release();
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                auto* released = $field_$.Release();
                if ($pbi$::DebugHardenForceCopyDefaultString()) {
                  $field_$.Set("", *this);
                }
                return released;
                "#,
            );
        }
    }

    fn write_set_allocated(&self, p: &mut Printer) {
        if self.is_oneof {
            p.emit(
                vec![],
                r#"
                if (has_$oneof_name$()) {
                  clear_$oneof_name$();
                }
                if (value != nullptr) {
                  set_has_$name$();
                  $field_$.InitAllocated(value, GetArena());
                }
                "#,
            );
            return;
        }
        p.emit(
            vec![],
            r#"
            if (value != nullptr) {
              $set_hasbit$
            } else {
              $clear_hasbit$
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            $field_$.SetAllocated(value, GetArena());
            "#,
        );
        if !self.has_default {
            p.emit(
                vec![],
                r#"
                if ($pbi$::DebugHardenForceCopyDefaultString() && $field_$.IsDefault()) {
                  $field_$.Set("", *this);
                }
                "#,
            );
        }
    }

    fn write_string_accessors(&self, p: &mut Printer) {
        variable::with(
            p,
            &[variable("release_name", self.base.release_name())],
            |p| {
                p.emit(
                    vec![
                        call("if_IsDefault", |p| self.write_default_check(p)),
                        call("update_hasbit", |p| self.write_hasbit_update(p)),
                        call("check_hasbit", |p| self.write_case_check(p)),
                        call("release_impl", |p| self.write_release(p)),
                        call("set_allocated_impl", |p| self.write_set_allocated(p)),
                    ],
                    r#"
                inline const ::std::string& $Msg$::$name$() const
                    ABSL_ATTRIBUTE_LIFETIME_BOUND {
                  $annotate_get$;
                  // @@protoc_insertion_point(field_get:$pkg.Msg.field$)
                  $if_IsDefault$;
                  return _internal_$name$();
                }
                template <typename Arg_, typename... Args_>
                PROTOBUF_ALWAYS_INLINE void $Msg$::set_$name$(Arg_&& arg, Args_... args) {
                  $pbi$::TSanWrite(&_impl_);
                  $update_hasbit$;
                  $field_$.$Set$(static_cast<Arg_&&>(arg), args..., *this);
                  $annotate_set$;
                  // @@protoc_insertion_point(field_set:$pkg.Msg.field$)
                }
                inline ::std::string* $nonnull$ $Msg$::mutable_$name$()
                    ABSL_ATTRIBUTE_LIFETIME_BOUND {
                  $update_hasbit$;
                  ::std::string* _s = _internal_mutable_$name$();
                  $annotate_mutable$;
                  // @@protoc_insertion_point(field_mutable:$pkg.Msg.field$)
                  return _s;
                }
                inline const ::std::string& $Msg$::_internal_$name$() const {
                  $pbi$::TSanRead(&_impl_);
                  $check_hasbit$;
                  return $field_$.Get();
                }
                inline void $Msg$::_internal_set_$name$(const ::std::string& value) {
                  $pbi$::TSanWrite(&_impl_);
                  $field_$.Set(value, *this);
                }
                inline ::std::string* $nonnull$ $Msg$::_internal_mutable_$name$() {
                  $pbi$::TSanWrite(&_impl_);
                  return $field_$.Mutable($lazy_args$, *this);
                }
                inline ::std::string* $nullable$ $Msg$::$release_name$() {
                  $pbi$::TSanWrite(&_impl_);
                  $annotate_release$;
                  // @@protoc_insertion_point(field_release:$pkg.Msg.field$)
                  $release_impl$;
                }
                inline void $Msg$::set_allocated_$name$(::std::string* $nullable$ value) {
                  $pbi$::TSanWrite(&_impl_);
                  $set_allocated_impl$;
                  $annotate_set$;
                  // @@protoc_insertion_point(field_set_allocated:$pkg.Msg.field$)
                }"#,
                );
            },
        );
    }

    fn write_view_accessors(&self, p: &mut Printer) {
        p.emit(
            vec![
                call("if_IsDefault", |p| self.write_default_check(p)),
                call("update_hasbit", |p| self.write_hasbit_update(p)),
                call("check_hasbit", |p| self.write_case_check(p)),
            ],
            r#"
            inline ::absl::string_view $Msg$::$name$() const
                ABSL_ATTRIBUTE_LIFETIME_BOUND {
              $annotate_get$;
              // @@protoc_insertion_point(field_get:$pkg.Msg.field$)
              $if_IsDefault$;
              return _internal_$name$();
            }
            template <typename Arg_>
            PROTOBUF_ALWAYS_INLINE void $Msg$::set_$name$(Arg_&& arg) {
              $pbi$::TSanWrite(&_impl_);
              $update_hasbit$;
              $field_$.Set(static_cast<Arg_&&>(arg), *this);
              $annotate_set$;
              // @@protoc_insertion_point(field_set:$pkg.Msg.field$)
            }
            inline ::absl::string_view $Msg$::_internal_$name$() const {
              $pbi$::TSanRead(&_impl_);
              $check_hasbit$;
              return $field_$.Get();
            }
            inline void $Msg$::_internal_set_$name$(::absl::string_view value) {
              $pbi$::TSanWrite(&_impl_);
              $field_$.Set(value, *this);
            }
            "#,
        );
    }
}

impl FieldCode for Singular<'_> {
    fn base(&self) -> Base<'_> {
        self.base
    }

    fn variables(&self) -> Vec<Variable> {
        let context = self.base.context;
        let default_name = context.default_constant(self.base.id);
        let default_field = format!("Impl_::{default_name}");
        let class = context.qualified_class_name(self.base.parent());
        let lazy_default = if self.is_micro_string {
            // `protoc` writes the prefix twice too.
            format!("Impl_::{default_field}")
        } else {
            format!("{class}::{default_field}")
        };
        let default_text = match (self.has_default, self.is_micro_string) {
            (true, _) => format!("{lazy_default}.get()"),
            (false, true) => "::absl::string_view()".to_string(),
            (false, false) => EMPTY_STRING.to_string(),
        };
        let lazy_arguments = if self.has_default {
            format!("{lazy_default},")
        } else {
            String::new()
        };
        let is_bytes = self.base.node().kind() == FieldType::Bytes;
        vec![
            self.base.default_value(),
            variable("kDefaultLen", context.default_string(self.base.id).len()),
            variable("default_variable_name", default_name),
            variable("default_variable_field", default_field),
            variable("kDefaultStr", default_text),
            variable("lazy_var", lazy_default),
            variable("lazy_args", lazy_arguments).with_suffix(","),
            variable("Set", if is_bytes { "SetBytes" } else { "Set" }),
        ]
    }

    fn private_members(&self, p: &mut Printer) {
        let class = if self.is_micro_string {
            "MicroString"
        } else {
            "ArenaStringPtr"
        };
        p.emit(
            vec![sub("Str", class)],
            r#"
            $pbi$::$Str$ $name$_;
            "#,
        );
    }

    fn merge_requires_arena(&self) -> bool {
        self.is_oneof
    }

    fn merge(&self, p: &mut Printer) {
        if self.is_oneof {
            p.emit(
                vec![],
                r#"
                if (oneof_needs_init) {
                  $this_mutable_field$.InitDefault();
                }
                $this_mutable_field$.Set(from._internal_$name$(), arena);
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                this_._internal_set_$name$(from._internal_$name$());
                "#,
            );
        }
    }

    fn non_inline_accessors(&self, p: &mut Printer) {
        if self.has_default && !self.is_micro_string {
            p.emit(
                vec![],
                r#"
                /*static*/ const ::_pbi::LazyString $Msg$::$default_variable_field${
                    {{$kDefault$, $kDefaultLen$}},
                    {nullptr},
                };
                "#,
            );
        }
    }

    fn byte_size(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            total_size += $kTagBytes$ + $pbi$::WireFormatLite::$DeclaredType$Size(
                                            this_._internal_$name$());
            "#,
        );
    }

    fn constexpr_initializer(&self, p: &mut Printer) {
        if !self.is_micro_string {
            p.emit(
                vec![],
                "$name$_(\n    \
                 &$pbi$::fixed_address_empty_string,\n    \
                 ::_pbi::ConstantInitialized())",
            );
        } else if self.has_default {
            p.emit(vec![], "$name$_($default_variable_field$)");
        } else {
            p.emit(vec![], "$name$_{}");
        }
    }

    fn member_initializer(&self, p: &mut Printer) {
        if !self.has_default {
            p.emit(vec![], "$name$_(arena)");
        } else if self.is_micro_string {
            p.emit(vec![], "$name$_($default_variable_field$)");
        } else {
            p.emit(vec![], "$name$_(arena, $default_variable_field$)");
        }
    }

    fn copy_initializer(&self, p: &mut Printer) {
        if self.has_default && !self.is_micro_string {
            p.emit(
                vec![],
                "$name$_(arena, from.$name$_, $default_variable_name$)",
            );
        } else {
            p.emit(vec![], "$name$_(arena, from.$name$_)");
        }
    }

    fn oneof_copy(&self, p: &mut Printer) {
        if self.has_default && !self.is_micro_string {
            p.emit(
                vec![],
                "new (&$field_$) decltype($field_$){\
                 arena, $from_field$, $default_variable_field$};\n",
            );
        } else {
            p.emit(
                vec![],
                "new (&$field_$) decltype($field_$){arena, $from_field$};\n",
            );
        }
    }

    fn static_members(&self, p: &mut Printer) {
        if self.has_default && self.is_micro_string {
            p.emit(
                vec![],
                r#"
                static constexpr auto $default_variable_name$ =
                    $pbi$::MicroString::MakeUnownedPayload(
                        ::absl::string_view($kDefault$, $kDefaultLen$));
                "#,
            );
        } else if self.has_default {
            p.emit(
                vec![],
                r#"
                static const $pbi$::LazyString $default_variable_name$;
                "#,
            );
        }
    }

    fn accessor_declarations(&self, p: &mut Printer) {
        if self.is_view {
            p.emit(
                vec![],
                r#"
                [[nodiscard]] $DEPRECATED$ ::absl::string_view $name$() const;
                template <typename Arg_ = ::std::string&&>
                $DEPRECATED$ void $set_name$(Arg_&& arg);
                "#,
            );
        } else if !has_unsupported_type(&self.base) {
            self.write_string_declarations(p);
        }
    }

    fn private_accessor_declarations(&self, p: &mut Printer) {
        if self.is_view {
            p.emit(
                vec![],
                r#"
                ::absl::string_view _internal_$name$() const;
                PROTOBUF_ALWAYS_INLINE void _internal_set_$name$(::absl::string_view value);
                "#,
            );
            return;
        }
        if has_unsupported_type(&self.base) {
            write_private_accessor_note(p);
            self.base
                .with_accessor_names(p, |p| self.write_string_declarations(p));
        }
        p.emit(
            vec![],
            r#"
            const ::std::string& _internal_$name$() const;
            PROTOBUF_ALWAYS_INLINE void _internal_set_$name$(const ::std::string& value);
            ::std::string* $nonnull$ _internal_mutable_$name$();
            "#,
        );
    }

    fn inline_accessors(&self, p: &mut Printer) {
        if self.is_view {
            self.write_view_accessors(p);
        } else {
            self.write_string_accessors(p);
        }
    }

    fn clear(&self, p: &mut Printer) {
        match (self.is_oneof, self.is_micro_string) {
            (true, true) => {
                p.emit(
                    vec![],
                    r#"
                    if (!$pbi$::HasArena(*this)) $field_$.Destroy();
                    "#,
                );
            }
            (true, false) => {
                p.emit(
                    vec![],
                    r#"
                    $field_$.Destroy();
                    "#,
                );
            }
            _ if self.has_default => {
                p.emit(
                    vec![],
                    r#"
                    $field_$.ClearToDefault($lazy_var$, *this);
                    "#,
                );
            }
            (false, true) => {
                p.emit(
                    vec![],
                    r#"
                    $field_$.Clear();
                    "#,
                );
            }
            (false, false) => {
                p.emit(
                    vec![],
                    r#"
                    $field_$.ClearToEmpty();
                    "#,
                );
            }
        }
    }

    fn clear_message(&self, p: &mut Printer) {
        if self.has_default {
            p.emit(
                vec![],
                r#"
                $this_mutable_field$.ClearToDefault($lazy_var$, this_);
                "#,
            );
        } else if self.is_micro_string {
            p.emit(
                vec![],
                r#"
                $this_mutable_field$.Clear();
                "#,
            );
        } else {
            p.emit(vec![], "$this_mutable_field$.ClearNonDefaultToEmpty();\n");
        }
    }

    fn swap(&self, p: &mut Printer) {
        if self.is_oneof {
            return;
        }
        if self.is_micro_string {
            p.emit(
                vec![],
                r#"
                $field_$.InternalSwap(&other->$field_$);
                "#,
            );
        } else if self.is_view {
            p.emit(
                vec![],
                r#"
                $field_$.InternalSwap(&$field_$, &other->$field_$, arena);
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                ::_pbi::ArenaStringPtr::InternalSwap(&$field_$, &other->$field_$, arena);
                "#,
            );
        }
    }

    fn copy_construct(&self, p: &mut Printer) {
        if !self.is_oneof && !self.is_micro_string {
            p.emit(
                vec![],
                r#"
                $field_$.InitDefault();
                "#,
            );
            if !self.has_default {
                p.emit(
                    vec![],
                    r#"
                    if ($pbi$::DebugHardenForceCopyDefaultString()) {
                      $field_$.Set("", *this);
                    }
                    "#,
                );
            }
        }
        let write_check = |p: &mut Printer| {
            if self.is_oneof {
                p.emit(vec![], "!from._internal_$name$().empty()");
            } else {
                p.emit(vec![], "CheckHasBit(from.$has_bits_array$, $has_mask$)");
            }
        };
        p.emit(
            vec![call("hazzer", write_check)],
            r#"
            if ($hazzer$) {
              $this_mutable_field$.Set(from._internal_$name$(), this_);
            }
            "#,
        );
    }

    fn destroy(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $this_mutable_field$.Destroy();
            "#,
        );
    }

    fn serialize(&self, p: &mut Printer) {
        let write_check = |p: &mut Printer| {
            let arguments = "_s.data(), static_cast<int>(_s.length()),";
            let context = self.base.context;
            write_utf8_check(p, context, self.base.id, arguments);
        };
        let class = if self.is_view {
            "::absl::string_view"
        } else {
            "::std::string&"
        };
        p.emit(
            vec![sub("string_type", class), call("utf8_check", write_check)],
            r#"
            const $string_type$ _s = this_._internal_$name$();
            $utf8_check$;
            target = stream->Write$DeclaredType$MaybeAliased($number$, _s, target);
            "#,
        );
    }
}

pub struct Repeated<'c> {
    base: Base<'c>,
    repeated_type: RepeatedType,
    is_view: bool,
}

impl<'c> Repeated<'c> {
    pub fn new(base: Base<'c>) -> Self {
        Self {
            base,
            repeated_type: base.context.repeated_type(base.id),
            is_view: is_view(&base),
        }
    }

    fn write_string_declarations(&self, p: &mut Printer) {
        let write_field = |p: &mut Printer| match self.repeated_type {
            RepeatedType::Legacy => {
                p.emit(
                    vec![],
                    r#"
                    [[nodiscard]] $DEPRECATED$ const
                        $pb$::RepeatedPtrField<::std::string>&
                        $name$() const;
                    [[nodiscard]] $DEPRECATED$ $pb$::RepeatedPtrField<::std::string>*
                        $nonnull$
                        $mutable_name$();
                    "#,
                );
            }
            RepeatedType::Proxy => {
                p.emit(
                    vec![],
                    r#"
                    [[nodiscard]] $DEPRECATED$
                        $pb$::RepeatedFieldProxy<const ::std::string>
                        $name$() const;
                    [[nodiscard]] $DEPRECATED$ $pb$::RepeatedFieldProxy<::std::string>
                    $mutable_name$();
                    "#,
                );
            }
        };
        p.emit(
            vec![call("decl_field_accessors", write_field)],
            r#"
            [[nodiscard]] $DEPRECATED$ const ::std::string& $name$(int index) const;
            $DEPRECATED$ ::std::string* $nonnull$ $mutable_name$(int index);
            template <typename Arg_ = const ::std::string&, typename... Args_>
            $DEPRECATED$ void set_$name$(int index, Arg_&& value, Args_... args);
            $DEPRECATED$ ::std::string* $nonnull$ $add_name$();
            template <typename Arg_ = const ::std::string&, typename... Args_>
            $DEPRECATED$ void $add_name$(Arg_&& value, Args_... args);
            $decl_field_accessors$;
            "#,
        );
    }

    fn write_view_declarations(&self, p: &mut Printer) {
        let write_field = |p: &mut Printer| match self.repeated_type {
            RepeatedType::Legacy => {
                p.emit(
                    vec![],
                    r#"
                    [[nodiscard]] $DEPRECATED$ const
                        $pb$::RepeatedPtrField<::std::string>&
                        $name$() const;
                    [[nodiscard]] $DEPRECATED$ $pb$::RepeatedPtrField<::std::string>*
                        $nonnull$
                        $mutable_name$();
                    "#,
                );
            }
            RepeatedType::Proxy => {
                p.emit(
                    vec![],
                    r#"
                    [[nodiscard]] $DEPRECATED$
                        $pb$::RepeatedFieldProxy<const ::absl::string_view>
                        $name$() const;
                    [[nodiscard]] $DEPRECATED$
                        $pb$::RepeatedFieldProxy<::absl::string_view>
                        $mutable_name$();
                    "#,
                );
            }
        };
        p.emit(
            vec![call("decl_field_accessors", write_field)],
            r#"
            [[nodiscard]] $DEPRECATED$ ::absl::string_view $name$(int index) const;
            template <typename Arg_ = ::std::string&&>
            $DEPRECATED$ void set_$name$(int index, Arg_&& value);
            template <typename Arg_ = ::std::string&&>
            $DEPRECATED$ void add_$name$(Arg_&& value);
            $decl_field_accessors$;
            "#,
        );
    }

    fn write_element_accessors(&self, p: &mut Printer) {
        let write_bytes_tag = |p: &mut Printer| {
            if self.base.node().kind() == FieldType::Bytes {
                p.emit(vec![], ", $pbi$::BytesTag{}");
            }
        };
        if self.is_view {
            p.emit(
                vec![call("bytes_tag", write_bytes_tag)],
                r#"
                inline ::absl::string_view $Msg$::$name$(int index) const
                    ABSL_ATTRIBUTE_LIFETIME_BOUND {
                  $annotate_get$;
                  // @@protoc_insertion_point(field_get:$pkg.Msg.field$)
                  return _internal_$name$().Get(index);
                }
                template <typename Arg_>
                inline void $Msg$::set_$name$(int index, Arg_&& value) {
                  $pbi$::AssignToString(
                      *_internal_mutable_$name$()->Mutable(index),
                      ::std::forward<Arg_>(value) $bytes_tag$);
                  $annotate_set$;
                  // @@protoc_insertion_point(field_set:$pkg.Msg.field$)
                }
                template <typename Arg_>
                inline void $Msg$::add_$name$(Arg_&& value) {
                  $pbi$::TSanWrite(&_impl_);
                  $pbi$::AddToRepeatedPtrField($pb$::MessageLite::internal_visibility(),
                                               GetArena(),
                                               *_internal_mutable_$name$(),
                                               ::std::forward<Arg_>(value) $bytes_tag$);
                  $set_hasbit$;
                  $annotate_add$;
                  // @@protoc_insertion_point(field_add:$pkg.Msg.field$)
                }
                "#,
            );
        } else {
            p.emit(
                vec![call("bytes_tag", write_bytes_tag)],
                r#"
                inline ::std::string* $nonnull$ $Msg$::add_$name$()
                    ABSL_ATTRIBUTE_LIFETIME_BOUND {
                  $pbi$::TSanWrite(&_impl_);
                  ::std::string* _s =
                      _internal_mutable_$name$()->InternalAddWithArena(
                          $pb$::MessageLite::internal_visibility(), GetArena());
                  $set_hasbit$;
                  $annotate_add_mutable$;
                  // @@protoc_insertion_point(field_add_mutable:$pkg.Msg.field$)
                  return _s;
                }
                inline const ::std::string& $Msg$::$name$(int index) const
                    ABSL_ATTRIBUTE_LIFETIME_BOUND {
                  $annotate_get$;
                  // @@protoc_insertion_point(field_get:$pkg.Msg.field$)
                  return _internal_$name$().Get(index);
                }
                inline ::std::string* $nonnull$ $Msg$::mutable_$name$(int index)
                    ABSL_ATTRIBUTE_LIFETIME_BOUND {
                  $annotate_mutable$;
                  // @@protoc_insertion_point(field_mutable:$pkg.Msg.field$)
                  return _internal_mutable_$name$()->Mutable(index);
                }
                template <typename Arg_, typename... Args_>
                inline void $Msg$::set_$name$(int index, Arg_&& value, Args_... args) {
                  $pbi$::AssignToString(
                      *_internal_mutable_$name$()->Mutable(index),
                      ::std::forward<Arg_>(value), args... $bytes_tag$);
                  $annotate_set$;
                  // @@protoc_insertion_point(field_set:$pkg.Msg.field$)
                }
                template <typename Arg_, typename... Args_>
                inline void $Msg$::add_$name$(Arg_&& value, Args_... args) {
                  $pbi$::TSanWrite(&_impl_);
                  $pbi$::AddToRepeatedPtrField(
                      $pb$::MessageLite::internal_visibility(), GetArena(),
                      *_internal_mutable_$name$(), ::std::forward<Arg_>(value),
                      args... $bytes_tag$);
                  $set_hasbit$;
                  $annotate_add$;
                  // @@protoc_insertion_point(field_add:$pkg.Msg.field$)
                }"#,
            );
        }
    }
}

impl FieldCode for Repeated<'_> {
    fn base(&self) -> Base<'_> {
        self.base
    }

    fn private_members(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $pb$::RepeatedPtrField<::std::string> $name$_;
            "#,
        );
    }

    fn clear_message(&self, p: &mut Printer) {
        p.emit(vec![], "$this_mutable_field$.Clear();\n");
    }

    fn clear(&self, p: &mut Printer) {
        p.emit(vec![], "$field_$.Clear();\n");
    }

    fn merge_requires_arena(&self) -> bool {
        true
    }

    fn merge(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            this_._internal_mutable_$name$()->InternalMergeFromWithArena(
                $pb$::MessageLite::internal_visibility(), arena,
                from._internal_$name$());
            "#,
        );
    }

    fn swap(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $field_$.InternalSwap(&other->$field_$);
            "#,
        );
    }

    fn byte_size(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            if (const $pb$::RepeatedPtrField<::std::string>& f = $this_field$;
                !f.empty()) {
              total_size += $kTagBytes$ * $pbi$::FromIntSize(f.size());
              for (const auto& v : f) {
                total_size += $pbi$::WireFormatLite::$DeclaredType$Size(v);
              }
            }
            "#,
        );
    }

    fn accessor_declarations(&self, p: &mut Printer) {
        if self.is_view {
            self.write_view_declarations(p);
        } else if !has_unsupported_type(&self.base) {
            self.write_string_declarations(p);
        }
    }

    fn private_accessor_declarations(&self, p: &mut Printer) {
        if has_unsupported_type(&self.base) {
            write_private_accessor_note(p);
            self.base
                .with_accessor_names(p, |p| self.write_string_declarations(p));
        }
        p.emit(
            vec![],
            r#"
            const $pb$::RepeatedPtrField<::std::string>& _internal_$name$() const;
            $pb$::RepeatedPtrField<::std::string>* $nonnull$ _internal_mutable_$name$();
            "#,
        );
    }

    fn inline_accessors(&self, p: &mut Printer) {
        self.write_element_accessors(p);
        match (self.repeated_type, self.is_view) {
            (RepeatedType::Legacy, _) => {
                p.emit(
                    vec![],
                    r#"
                    inline const $pb$::RepeatedPtrField<::std::string>& $Msg$::$name$()
                        const ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $annotate_list$;
                      // @@protoc_insertion_point(field_list:$pkg.Msg.field$)
                      return _internal_$name$();
                    }
                    inline $pb$::RepeatedPtrField<::std::string>* $nonnull$
                    $Msg$::mutable_$name$() ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $set_hasbit$;
                      $annotate_mutable_list$;
                      // @@protoc_insertion_point(field_mutable_list:$pkg.Msg.field$)
                      $pbi$::TSanWrite(&_impl_);
                      return _internal_mutable_$name$();
                    }
                    "#,
                );
            }
            (RepeatedType::Proxy, false) => {
                p.emit(
                    vec![],
                    r#"
                    inline $pb$::RepeatedFieldProxy<const ::std::string> $Msg$::$name$()
                        const ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $annotate_list$;
                      // @@protoc_insertion_point(field_list:$pkg.Msg.field$)
                      return $pbi$::RepeatedFieldProxyInternalPrivateAccessHelper<
                          const ::std::string>::Construct(_internal_$name$());
                    }
                    inline $pb$::RepeatedFieldProxy<::std::string>
                    $Msg$::mutable_$name$() ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $set_hasbit$;
                      $annotate_mutable_list$;
                      // @@protoc_insertion_point(field_mutable_list:$pkg.Msg.field$)
                      $pbi$::TSanWrite(&_impl_);
                      return $pbi$::RepeatedFieldProxyInternalPrivateAccessHelper<
                          ::std::string>::
                          Construct(*_internal_mutable_$name$(), GetArena());
                    }
                    "#,
                );
            }
            (RepeatedType::Proxy, true) => {
                p.emit(
                    vec![],
                    r#"
                    inline $pb$::RepeatedFieldProxy<const ::absl::string_view>
                    $Msg$::$name$() const ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $annotate_list$;
                      // @@protoc_insertion_point(field_list:$pkg.Msg.field$)
                      return $pbi$::RepeatedFieldProxyInternalPrivateAccessHelper<
                          const ::absl::string_view>::
                          Construct(_internal_$name$());
                    }
                    inline $pb$::RepeatedFieldProxy<::absl::string_view>
                    $Msg$::mutable_$name$() ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $set_hasbit$;
                      $annotate_mutable_list$;
                      // @@protoc_insertion_point(field_mutable_list:$pkg.Msg.field$)
                      $pbi$::TSanWrite(&_impl_);
                      return $pbi$::RepeatedFieldProxyInternalPrivateAccessHelper<
                          ::absl::string_view>::
                          Construct(*_internal_mutable_$name$(), GetArena());
                    }
                    "#,
                );
            }
        }
        p.emit(
            vec![],
            r#"
            inline const $pb$::RepeatedPtrField<::std::string>&
            $Msg$::_internal_$name$() const {
              $pbi$::TSanRead(&_impl_);
              return $field_$;
            }
            inline $pb$::RepeatedPtrField<::std::string>* $nonnull$
            $Msg$::_internal_mutable_$name$() {
              $pbi$::TSanRead(&_impl_);
              return &$field_$;
            }
            "#,
        );
    }

    fn serialize(&self, p: &mut Printer) {
        let write_check = |p: &mut Printer| {
            let arguments = "s.data(), static_cast<int>(s.length()),";
            let context = self.base.context;
            write_utf8_check(p, context, self.base.id, arguments);
        };
        p.emit(
            vec![call("utf8_check", write_check)],
            r#"
            for (const auto& s : $this_field$) {
              $utf8_check$;
              target = stream->Write$DeclaredType$($number$, s, target);
            }
            "#,
        );
    }
}
