//! Enums.

use crate::analyzer::pool::DefaultValue;
use crate::generator::{call, Printer};

use super::{Base, FieldCode};
use crate::languages::cpp::field_traits::{int32_literal, RepeatedType};
use crate::languages::cpp::variable::{variable, Variable};

fn variables(base: &Base) -> Vec<Variable> {
    let context = base.context;
    let node = base.node();
    let enum_type = node.enum_type.map(|id| context.qualified_enum_name(id));
    let enum_type = enum_type.unwrap_or_default();
    let assertion = if context.keeps_unknown_enum_values(base.id) {
        String::new()
    } else {
        // `protoc` writes the line breaks and spaces of its own source too.
        let indent = " ".repeat(42);
        format!(
            "\n{indent}assert(::google::protobuf::internal::ValidateEnum(\n\
             {indent}    value, {enum_type}_internal_data_));\n{}",
            " ".repeat(40)
        )
    };
    let default = match node.default_value {
        DefaultValue::Enum(value) => context.pool[value].number,
        _ => 0,
    };
    vec![
        variable("Enum", enum_type),
        variable("kDefault", int32_literal(default)),
        variable("assert_valid", assertion).with_suffix(";"),
    ]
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

    fn private_members(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            int $name$_;
            "#,
        );
    }

    fn clear_message(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $this_mutable_field$ = $kDefault$;
            "#,
        );
    }

    fn clear(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $field_$ = $kDefault$;
            "#,
        );
    }

    fn merge(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $this_mutable_field$ = $from_field$;
            "#,
        );
    }

    fn swap(&self, p: &mut Printer) {
        if !self.0.is_oneof() {
            p.emit(
                vec![],
                r#"
                swap($field_$, other->$field_$);
                "#,
            );
        }
    }

    fn copy_construct(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $this_mutable_field$ = $from_field$;
            "#,
        );
    }

    fn serialize(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            target = stream->EnsureSpace(target);
            target = ::_pbi::WireFormatLite::WriteEnumToArray(
                $number$, this_._internal_$name$(), target);
            "#,
        );
    }

    fn byte_size(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            total_size += $kTagBytes$ +
                          ::_pbi::WireFormatLite::EnumSize(this_._internal_$name$());
            "#,
        );
    }

    fn accessor_declarations(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            [[nodiscard]] $DEPRECATED$ $Enum$ $name$() const;
            $DEPRECATED$ void $set_name$($Enum$ value);
            "#,
        );
    }

    fn private_accessor_declarations(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $Enum$ $_internal_name$() const;
            void $_internal_set_name$($Enum$ value);
            "#,
        );
    }

    fn inline_accessors(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            inline $Enum$ $Msg$::$name$() const {
              $annotate_get$;
              // @@protoc_insertion_point(field_get:$pkg.Msg.field$)
              return _internal_$name$();
            }
            "#,
        );
        if self.0.is_oneof() {
            p.emit(
                vec![],
                r#"
                inline void $Msg$::set_$name$($Enum$ value) {
                  $assert_valid$;
                  if ($not_has_field$) {
                    clear_$oneof_name$();
                    set_has_$name$();
                  }
                  $field_$ = value;
                  $annotate_set$;
                  // @@protoc_insertion_point(field_set:$pkg.Msg.field$)
                }
                inline $Enum$ $Msg$::_internal_$name$() const {
                  if ($has_field$) {
                    return static_cast<$Enum$>($field_$);
                  }
                  return static_cast<$Enum$>($kDefault$);
                }
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                inline void $Msg$::set_$name$($Enum$ value) {
                  _internal_set_$name$(value);
                  $set_hasbit$;
                  $annotate_set$;
                  // @@protoc_insertion_point(field_set:$pkg.Msg.field$)
                }
                inline $Enum$ $Msg$::_internal_$name$() const {
                  $pbi$::TSanRead(&_impl_);
                  return static_cast<$Enum$>($field_$);
                }
                inline void $Msg$::_internal_set_$name$($Enum$ value) {
                  $pbi$::TSanWrite(&_impl_);
                  $assert_valid$;
                  $field_$ = value;
                }
                "#,
            );
        }
    }
}

pub struct Repeated<'c> {
    base: Base<'c>,
    repeated_type: RepeatedType,
    has_cached_size: bool,
}

impl<'c> Repeated<'c> {
    pub fn new(base: Base<'c>) -> Self {
        let node = base.node();
        Self {
            base,
            repeated_type: base.context.repeated_type(base.id),
            has_cached_size: node.is_packed() && base.context.has_generated_methods(node.file),
        }
    }

    fn write_tag_size(&self, p: &mut Printer) {
        if self.base.node().is_packed() {
            p.emit(
                vec![],
                r#"
                data_size == 0
                    ? 0
                    : $kTagBytes$ + ::_pbi::WireFormatLite::Int32Size(
                                        static_cast<::int32_t>(data_size));
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                ::size_t{$kTagBytes$} *
                    ::_pbi::FromIntSize(this_._internal_$name$_size());
                "#,
            );
        }
    }
}

impl FieldCode for Repeated<'_> {
    fn base(&self) -> Base<'_> {
        self.base
    }

    fn variables(&self) -> Vec<Variable> {
        let mut variables = variables(&self.base);
        let cached_size = format!("_{}_cached_byte_size_", self.base.name());
        variables.push(variable("cached_size_name", cached_size));
        variables
    }

    fn private_members(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $pb$::RepeatedField<int> $name$_;
            "#,
        );
    }

    fn secondary_private_members(&self, p: &mut Printer) {
        if self.has_cached_size {
            p.emit(
                vec![],
                r#"
                $pbi$::CachedSize $cached_size_name$;
                "#,
            );
        }
    }

    fn clear_message(&self, p: &mut Printer) {
        p.emit(vec![], "$this_mutable_field$.Clear();\n");
    }

    fn clear(&self, p: &mut Printer) {
        p.emit(vec![], "$field_$.Clear();\n");
    }

    fn merge(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            this_._internal_mutable_$name$()->MergeFrom(from._internal_$name$());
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

    fn accessor_declarations(&self, p: &mut Printer) {
        let write_field = |p: &mut Printer| match self.repeated_type {
            RepeatedType::Legacy => {
                p.emit(
                    vec![],
                    r#"
                    [[nodiscard]] $DEPRECATED$ const $pb$::RepeatedField<int>& $name$()
                        const;
                    [[nodiscard]] $DEPRECATED$ $pb$::RepeatedField<int>* $nonnull$ $mutable_name$();
                    "#,
                );
            }
            RepeatedType::Proxy => {
                p.emit(
                    vec![],
                    r#"
                    [[nodiscard]] $DEPRECATED$ $pb$::RepeatedFieldProxy<const $Enum$>
                    $name$() const;
                    [[nodiscard]] $DEPRECATED$ $pb$::RepeatedFieldProxy<$Enum$> $mutable_name$();
                    "#,
                );
            }
        };
        p.emit(
            vec![call("decl_field_accessors", write_field)],
            r#"
            [[nodiscard]] $DEPRECATED$ $Enum$ $name$(int index) const;
            $DEPRECATED$ void $set_name$(int index, $Enum$ value);
            $DEPRECATED$ void $add_name$($Enum$ value);
            $decl_field_accessors$;
            "#,
        );
    }

    fn private_accessor_declarations(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            const $pb$::RepeatedField<int>& $_internal_name$() const;
            $pb$::RepeatedField<int>* $nonnull$ $_internal_mutable_name$();
            "#,
        );
    }

    fn inline_accessors(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            inline $Enum$ $Msg$::$name$(int index) const {
              $annotate_get$;
              // @@protoc_insertion_point(field_get:$pkg.Msg.field$)
              return static_cast<$Enum$>(_internal_$name$().Get(index));
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline void $Msg$::set_$name$(int index, $Enum$ value) {
              $assert_valid$;
              _internal_mutable_$name$()->Set(index, value);
              $annotate_set$
              // @@protoc_insertion_point(field_set:$pkg.Msg.field$)
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline void $Msg$::add_$name$($Enum$ value) {
              $assert_valid$;
              $pbi$::TSanWrite(&_impl_);
              _internal_mutable_$name$()
                  ->InternalAddWithArena<const $pb$::MessageLite*>(
                      internal_visibility(), this, value);
              $set_hasbit$;
              $annotate_add$
              // @@protoc_insertion_point(field_add:$pkg.Msg.field$)
            }
            "#,
        );
        match self.repeated_type {
            RepeatedType::Legacy => {
                p.emit(
                    vec![],
                    r#"
                    inline const $pb$::RepeatedField<int>& $Msg$::$name$() const
                        ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $annotate_list$;
                      // @@protoc_insertion_point(field_list:$pkg.Msg.field$)
                      return _internal_$name$();
                    }
                    "#,
                );
                p.emit(
                    vec![],
                    r#"
                    inline $pb$::RepeatedField<int>* $nonnull$ $Msg$::mutable_$name$()
                        ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $set_hasbit$;
                      $annotate_mutable_list$;
                      // @@protoc_insertion_point(field_mutable_list:$pkg.Msg.field$)
                      $pbi$::TSanWrite(&_impl_);
                      return _internal_mutable_$name$();
                    }
                    "#,
                );
            }
            RepeatedType::Proxy => {
                p.emit(
                    vec![],
                    r#"
                    inline $pb$::RepeatedFieldProxy<const $Enum$> $Msg$::$name$() const
                        ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $annotate_list$;
                      // @@protoc_insertion_point(field_list:$pkg.Msg.field$)
                      return $pbi$::RepeatedFieldProxyInternalPrivateAccessHelper<
                          const $Enum$>::Construct(_internal_$name$());
                    }
                    "#,
                );
                p.emit(
                    vec![],
                    r#"
                    inline $pb$::RepeatedFieldProxy<$Enum$> $Msg$::mutable_$name$()
                        ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $set_hasbit$;
                      $annotate_mutable_list$;
                      // @@protoc_insertion_point(field_mutable_list:$pkg.Msg.field$)
                      $pbi$::TSanWrite(&_impl_);
                      return $pbi$::RepeatedFieldProxyInternalPrivateAccessHelper<
                          $Enum$>::Construct(*_internal_mutable_$name$(),
                                             GetArena());
                    }
                    "#,
                );
            }
        }
        p.emit(
            vec![],
            r#"
            inline const $pb$::RepeatedField<int>& $Msg$::_internal_$name$()
                const {
              $pbi$::TSanRead(&_impl_);
              return $field_$;
            }
            inline $pb$::RepeatedField<int>* $nonnull$
            $Msg$::_internal_mutable_$name$() {
              $pbi$::TSanRead(&_impl_);
              return &$field_$;
            }
            "#,
        );
    }

    fn serialize(&self, p: &mut Printer) {
        if !self.base.node().is_packed() {
            p.emit(
                vec![],
                r#"
                for (int v : this_._internal_$name$()) {
                  target = stream->EnsureSpace(target);
                  target = ::_pbi::WireFormatLite::WriteEnumToArray($number$, v, target);
                }
                "#,
            );
            return;
        }
        let write_byte_size = |p: &mut Printer| {
            if self.has_cached_size {
                p.emit(
                    vec![],
                    "::size_t byte_size = this_._impl_.$cached_size_name$.Get();",
                );
            } else {
                p.emit(
                    vec![],
                    r#"
                    ::size_t byte_size = 0;
                    for (int v : this_._internal_$name$()) {
                      byte_size += ::_pbi::WireFormatLite::EnumSize(v);
                    }
                    "#,
                );
            }
        };
        p.emit(
            vec![call("byte_size", write_byte_size)],
            r#"
            {
              $byte_size$;
              if (byte_size > 0) {
                target = stream->WriteEnumPacked(
                    $number$, this_._internal_$name$(), byte_size, target);
              }
            }
            "#,
        );
    }

    fn byte_size(&self, p: &mut Printer) {
        if self.has_cached_size {
            p.emit(
                vec![],
                r#"
                total_size += ::_pbi::WireFormatLite::EnumSizeWithPackedTagSize(
                    this_._internal_$name$(), $kTagBytes$, this_._impl_.$cached_size_name$);
                "#,
            );
            return;
        }
        p.emit(
            vec![call("tag_size", |p| self.write_tag_size(p))],
            r#"
            ::size_t data_size =
                ::_pbi::WireFormatLite::EnumSize(this_._internal_$name$());
            ::size_t tag_size = $tag_size$;
            total_size += data_size + tag_size;
            "#,
        );
    }
}
