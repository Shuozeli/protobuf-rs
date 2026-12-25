//! `bytes` that are kept in an `absl::Cord`.

use crate::generator::number_format::c_escape;
use crate::generator::Printer;

use super::{Base, FieldCode};
use crate::languages::cpp::variable::{variable, Variable};

fn has_default(base: &Base) -> bool {
    !base.context.default_string(base.id).is_empty()
}

fn variables(base: &Base) -> Vec<Variable> {
    let context = base.context;
    let default = context.default_string(base.id);
    let default_name = context.default_constant(base.id);
    let default_field = format!("Impl_::{default_name}");
    let default_variable = if default.is_empty() {
        "::google::protobuf::internal::GetEmptyCordAlreadyInited()".to_string()
    } else {
        let class = context.qualified_class_name(base.parent());
        format!("{class}::{default_field}")
    };
    vec![
        variable("default", format!("\"{}\"", c_escape(default))),
        variable("default_length", default.len()),
        variable("default_variable_name", default_name),
        variable("default_variable_field", default_field),
        variable("default_variable", default_variable),
    ]
}

fn write_accessor_declarations(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
        [[nodiscard]] $DEPRECATED$ const ::absl::Cord& $name$() const;
        $DEPRECATED$void $set_name$(::absl::Cord value);
        $DEPRECATED$void $set_name$(::absl::string_view value);
        "#,
    );
}

fn write_private_accessor_declarations(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
        const ::absl::Cord& $_internal_name$() const;
        void $_internal_set_name$(::absl::Cord value);
        ::absl::Cord* $nonnull$ $_internal_mutable_name$();
        "#,
    );
}

fn write_serialize(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
        target =
            stream->Write$DeclaredType$($number$, this_._internal_$name$(), target);
        "#,
    );
}

fn write_byte_size(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
        total_size += $kTagBytes$ + $pbi$::WireFormatLite::$DeclaredType$Size(
                                        this_._internal_$name$());
        "#,
    );
}

pub struct Singular<'c>(Base<'c>);

impl<'c> Singular<'c> {
    pub fn new(base: Base<'c>) -> Self {
        Self(base)
    }
}

impl FieldCode for Singular<'_> {
    fn base(&self) -> Base<'_> {
        self.0
    }

    fn variables(&self) -> Vec<Variable> {
        variables(&self.0)
    }

    fn constexpr_initializer(&self, p: &mut Printer) {
        if has_default(&self.0) {
            p.emit(
                vec![],
                r#"
                $name$_ {
                  ::absl::strings_internal::MakeStringConstant(
                      $Msg$::Impl_::_default_$name$_func_{})
                }
                "#,
            );
        } else {
            p.emit(vec![], "$name$_ {}");
        }
    }

    fn member_initializer(&self, p: &mut Printer) {
        if has_default(&self.0) {
            p.emit(
                vec![],
                r#"$name$_ { ::absl::string_view($default$, $default_length$) }
      "#,
            );
        } else {
            p.emit(vec![], "$name$_ {}");
        }
    }

    fn copy_initializer(&self, p: &mut Printer) {
        p.emit(vec![], "$name$_ { from.$name$_ }");
    }

    fn private_members(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            ::absl::Cord $name$_;
            "#,
        );
        if has_default(&self.0) {
            p.emit(
                vec![],
                r#"
                struct _default_$name$_func_ {
                  constexpr ::absl::string_view operator()() const {
                    return ::absl::string_view($default$, $default_length$);
                  }
                };
                "#,
            );
        }
    }

    fn accessor_declarations(&self, p: &mut Printer) {
        write_accessor_declarations(p);
    }

    fn private_accessor_declarations(&self, p: &mut Printer) {
        write_private_accessor_declarations(p);
    }

    fn inline_accessors(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            inline const ::absl::Cord& $Msg$::_internal_$name$() const {
              return $field_$;
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline const ::absl::Cord& $Msg$::$name$() const
                ABSL_ATTRIBUTE_LIFETIME_BOUND {
              $annotate_get$;
              // @@protoc_insertion_point(field_get:$pkg.Msg.field$)
              return _internal_$name$();
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline void $Msg$::_internal_set_$name$(::absl::Cord value) {
              $field_$ = ::std::move(value);
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline void $Msg$::set_$name$(::absl::Cord value) {
              $set_hasbit$;
              _internal_set_$name$(::std::move(value));
              $annotate_set$;
              // @@protoc_insertion_point(field_set:$pkg.Msg.field$)
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline void $Msg$::set_$name$(::absl::string_view value) {
              $set_hasbit$;
              $field_$ = value;
              $annotate_set$;
              // @@protoc_insertion_point(field_set_string_piece:$pkg.Msg.field$)
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline ::absl::Cord* $nonnull$ $Msg$::_internal_mutable_$name$() {
              return &$field_$;
            }
            "#,
        );
    }

    fn clear(&self, p: &mut Printer) {
        if has_default(&self.0) {
            p.emit(
                vec![],
                r#"
                $field_$ = ::absl::string_view($default$, $default_length$);
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                $field_$.Clear();
                "#,
            );
        }
    }

    fn clear_message(&self, p: &mut Printer) {
        if has_default(&self.0) {
            p.emit(
                vec![],
                r#"
                $this_mutable_field$ = ::absl::string_view($default$, $default_length$);
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                $this_mutable_field$.Clear();
                "#,
            );
        }
    }

    fn merge(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            this_._internal_set_$name$(from._internal_$name$());
            "#,
        );
    }

    fn swap(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $field_$.swap(other->$field_$);
            "#,
        );
    }

    fn needs_arena_destructor(&self) -> bool {
        true
    }

    fn destroy_on_arena(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $this_mutable_field$.::absl::Cord::~Cord();
            "#,
        );
    }

    fn serialize(&self, p: &mut Printer) {
        write_serialize(p);
    }

    fn byte_size(&self, p: &mut Printer) {
        write_byte_size(p);
    }
}

/// The member is a pointer to the cord.
pub struct Oneof<'c>(Base<'c>);

impl<'c> Oneof<'c> {
    pub fn new(base: Base<'c>) -> Self {
        Self(base)
    }
}

impl FieldCode for Oneof<'_> {
    fn base(&self) -> Base<'_> {
        self.0
    }

    fn variables(&self) -> Vec<Variable> {
        variables(&self.0)
    }

    fn private_members(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            ::absl::Cord* $nonnull$ $name$_;
            "#,
        );
    }

    fn static_members(&self, p: &mut Printer) {
        if has_default(&self.0) {
            p.emit(
                vec![],
                r#"
                struct _default_$name$_func_ {
                  constexpr ::absl::string_view operator()() const {
                    return ::absl::string_view($default$, $default_length$);
                  }
                };
                static const ::absl::Cord $default_variable_name$;
                "#,
            );
        }
    }

    fn accessor_declarations(&self, p: &mut Printer) {
        write_accessor_declarations(p);
    }

    fn private_accessor_declarations(&self, p: &mut Printer) {
        write_private_accessor_declarations(p);
    }

    fn inline_accessors(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            inline const ::absl::Cord& $Msg$::_internal_$name$() const {
              if ($has_field$) {
                return *$field_$;
              }
              return $default_variable$;
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline const ::absl::Cord& $Msg$::$name$() const
                ABSL_ATTRIBUTE_LIFETIME_BOUND {
              $annotate_get$;
              // @@protoc_insertion_point(field_get:$pkg.Msg.field$)
              return _internal_$name$();
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline void $Msg$::set_$name$(::absl::Cord value) {
              if ($not_has_field$) {
                clear_$oneof_name$();
                set_has_$name$();
                $field_$ = $pb$::Arena::Create<::absl::Cord>(GetArena());
              }
              *$field_$ = ::std::move(value);
              $annotate_set$;
              // @@protoc_insertion_point(field_set:$pkg.Msg.field$)
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline void $Msg$::set_$name$(::absl::string_view value) {
              if ($not_has_field$) {
                clear_$oneof_name$();
                set_has_$name$();
                $field_$ = $pb$::Arena::Create<::absl::Cord>(GetArena());
              }
              *$field_$ = value;
              $annotate_set$;
              // @@protoc_insertion_point(field_set_string_piece:$pkg.Msg.field$)
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline ::absl::Cord* $nonnull$ $Msg$::_internal_mutable_$name$() {
              if ($not_has_field$) {
                clear_$oneof_name$();
                set_has_$name$();
                $field_$ = $pb$::Arena::Create<::absl::Cord>(GetArena());
              }
              return $field_$;
            }
            "#,
        );
    }

    fn non_inline_accessors(&self, p: &mut Printer) {
        if has_default(&self.0) {
            p.emit(
                vec![],
                r#"
                PROTOBUF_ATTRIBUTE_NO_DESTROY PROTOBUF_CONSTINIT const ::absl::Cord
                    $Msg$::$default_variable_field$(
                        ::absl::strings_internal::MakeStringConstant(
                            _default_$name$_func_{}));
                "#,
            );
        }
    }

    fn oneof_copy(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $field_$ = $pb$::Arena::Create<absl::Cord>(arena, *$from_field$);
            "#,
        );
    }

    fn clear(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            if (!$pbi$::HasArena(*this)) {
              delete $field_$;
            }
            "#,
        );
    }

    /// Members of a oneof are swapped together.
    fn swap(&self, _p: &mut Printer) {}

    fn merge_requires_arena(&self) -> bool {
        true
    }

    fn merge(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            if (oneof_needs_init) {
              $this_mutable_field$ = $pb$::Arena::Create<absl::Cord>(arena);
            }
            *$this_mutable_field$ = *$from_field$;
            "#,
        );
    }

    fn serialize(&self, p: &mut Printer) {
        write_serialize(p);
    }

    fn byte_size(&self, p: &mut Printer) {
        write_byte_size(p);
    }
}
