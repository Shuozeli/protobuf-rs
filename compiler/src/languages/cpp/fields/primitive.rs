//! Numbers and `bool`.

use crate::generator::{call, sub, Printer};
use crate::schema::FieldType;

use super::{Base, FieldCode};
use crate::languages::cpp::field_traits::{fixed_size, primitive_type, RepeatedType};
use crate::languages::cpp::variable::{variable, Variable};

fn variables(base: &Base) -> Vec<Variable> {
    vec![variable("Type", primitive_type(base.node().value_kind()))]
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
        let mut variables = variables(&self.0);
        variables.push(self.0.default_value());
        variables
    }

    fn private_members(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $Type$ $name$_;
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

    fn accessor_declarations(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            [[nodiscard]] $DEPRECATED$ $Type$ $name$() const;
            $DEPRECATED$ void $set_name$($Type$ value);
            "#,
        );
    }

    fn private_accessor_declarations(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $Type$ $_internal_name$() const;
            void $_internal_set_name$($Type$ value);
            "#,
        );
    }

    fn inline_accessors(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            inline $Type$ $Msg$::$name$() const {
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
                inline void $Msg$::set_$name$($Type$ value) {
                  if ($not_has_field$) {
                    clear_$oneof_name$();
                    set_has_$name$();
                  }
                  $field_$ = value;
                  $annotate_set$;
                  // @@protoc_insertion_point(field_set:$pkg.Msg.field$)
                }
                inline $Type$ $Msg$::_internal_$name$() const {
                  if ($has_field$) {
                    return $field_$;
                  }
                  return $kDefault$;
                }
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                inline void $Msg$::set_$name$($Type$ value) {
                  _internal_set_$name$(value);
                  $set_hasbit$;
                  $annotate_set$;
                  // @@protoc_insertion_point(field_set:$pkg.Msg.field$)
                }
                inline $Type$ $Msg$::_internal_$name$() const {
                  $pbi$::TSanRead(&_impl_);
                  return $field_$;
                }
                inline void $Msg$::_internal_set_$name$($Type$ value) {
                  $pbi$::TSanWrite(&_impl_);
                  $field_$ = value;
                }
                "#,
            );
        }
    }

    fn serialize(&self, p: &mut Printer) {
        let node = self.0.node();
        let is_common = matches!(node.kind(), FieldType::Int32 | FieldType::Int64);
        if node.number < 16 && is_common {
            p.emit(
                vec![],
                r#"
                target =
                    $pbi$::WireFormatLite::Write$DeclaredType$ToArrayWithField<$number$>(
                        stream, this_._internal_$name$(), target);
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                target = stream->EnsureSpace(target);
                target = ::_pbi::WireFormatLite::Write$DeclaredType$ToArray(
                    $number$, this_._internal_$name$(), target);
                "#,
            );
        }
    }

    fn byte_size(&self, p: &mut Printer) {
        let node = self.0.node();
        let tag_size = super::tag_size(node.number, node.kind());
        if let Some(size) = fixed_size(node.kind()) {
            p.emit(
                vec![sub("kFixedBytes", tag_size + size)],
                r#"
                total_size += $kFixedBytes$;
                "#,
            );
        } else if tag_size == 1 {
            p.emit(
                vec![],
                r#"
                total_size += ::_pbi::WireFormatLite::$DeclaredType$SizePlusOne(
                    this_._internal_$name$());
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                total_size += $kTagBytes$ + ::_pbi::WireFormatLite::$DeclaredType$Size(
                                                this_._internal_$name$());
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
        let is_packed_varint = node.is_packed() && fixed_size(node.kind()).is_none();
        Self {
            base,
            repeated_type: base.context.repeated_type(base.id),
            has_cached_size: is_packed_varint && base.context.has_generated_methods(node.file),
        }
    }

    fn write_data_size(&self, p: &mut Printer) {
        if let Some(size) = fixed_size(self.base.node().kind()) {
            p.emit(
                vec![sub("kFixed", size)],
                r#"
                ::size_t{$kFixed$} *
                    ::_pbi::FromIntSize(this_._internal_$name$_size());
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                ::_pbi::WireFormatLite::$DeclaredType$Size(
                    this_._internal_$name$());
                "#,
            );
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
        variables.push(variable("_cached_size_", cached_size));
        variables
    }

    fn private_members(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $pb$::RepeatedField<$Type$> $name$_;
            "#,
        );
    }

    fn secondary_private_members(&self, p: &mut Printer) {
        if self.has_cached_size {
            p.emit(
                vec![],
                r#"
                $pbi$::CachedSize $_cached_size_$;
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
                    [[nodiscard]] $DEPRECATED$ const $pb$::RepeatedField<$Type$>& $name$()
                        const;
                    $DEPRECATED$ $pb$::RepeatedField<$Type$>* $nonnull$ $mutable_name$();
                    "#,
                );
            }
            RepeatedType::Proxy => {
                p.emit(
                    vec![],
                    r#"
                    [[nodiscard]] $DEPRECATED$ $pb$::RepeatedFieldProxy<const $Type$>
                    $name$() const;
                    [[nodiscard]] $DEPRECATED$ $pb$::RepeatedFieldProxy<$Type$> $mutable_name$();
                    "#,
                );
            }
        };
        p.emit(
            vec![call("decl_field_accessors", write_field)],
            r#"
            [[nodiscard]] $DEPRECATED$ $Type$ $name$(int index) const;
            $DEPRECATED$ void $set_name$(int index, $Type$ value);
            $DEPRECATED$ void $add_name$($Type$ value);
            $decl_field_accessors$;
            "#,
        );
    }

    fn private_accessor_declarations(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            const $pb$::RepeatedField<$Type$>& $_internal_name$() const;
            $pb$::RepeatedField<$Type$>* $nonnull$ $_internal_mutable_name$();
            "#,
        );
    }

    fn inline_accessors(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            inline $Type$ $Msg$::$name$(int index) const {
              $annotate_get$;
              // @@protoc_insertion_point(field_get:$pkg.Msg.field$)
              return _internal_$name$().Get(index);
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline void $Msg$::set_$name$(int index, $Type$ value) {
              $annotate_set$;
              _internal_mutable_$name$()->Set(index, value);
              // @@protoc_insertion_point(field_set:$pkg.Msg.field$)
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline void $Msg$::add_$name$($Type$ value) {
              $pbi$::TSanWrite(&_impl_);
              _internal_mutable_$name$()
                  ->InternalAddWithArena<const $pb$::MessageLite*>(
                      internal_visibility(), this, value);
              $set_hasbit$;
              $annotate_add$;
              // @@protoc_insertion_point(field_add:$pkg.Msg.field$)
            }
            "#,
        );
        match self.repeated_type {
            RepeatedType::Legacy => {
                p.emit(
                    vec![],
                    r#"
                    inline const $pb$::RepeatedField<$Type$>& $Msg$::$name$() const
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
                    inline $pb$::RepeatedField<$Type$>* $nonnull$ $Msg$::mutable_$name$()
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
                    inline $pb$::RepeatedFieldProxy<const $Type$> $Msg$::$name$() const
                        ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $annotate_list$;
                      // @@protoc_insertion_point(field_list:$pkg.Msg.field$)
                      return $pbi$::RepeatedFieldProxyInternalPrivateAccessHelper<
                          const $Type$>::Construct(_internal_$name$());
                    }
                    "#,
                );
                p.emit(
                    vec![],
                    r#"
                    inline $pb$::RepeatedFieldProxy<$Type$> $Msg$::mutable_$name$()
                        ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $set_hasbit$;
                      $annotate_mutable_list$;
                      // @@protoc_insertion_point(field_mutable_list:$pkg.Msg.field$)
                      $pbi$::TSanWrite(&_impl_);
                      return $pbi$::RepeatedFieldProxyInternalPrivateAccessHelper<
                          $Type$>::Construct(*_internal_mutable_$name$(),
                                             GetArena());
                    }
                    "#,
                );
            }
        }
        p.emit(
            vec![],
            r#"
            inline const $pb$::RepeatedField<$Type$>&
            $Msg$::_internal_$name$() const {
              $pbi$::TSanRead(&_impl_);
              return $field_$;
            }
            inline $pb$::RepeatedField<$Type$>* $nonnull$
            $Msg$::_internal_mutable_$name$() {
              $pbi$::TSanRead(&_impl_);
              return &$field_$;
            }
            "#,
        );
    }

    fn serialize(&self, p: &mut Printer) {
        let node = self.base.node();
        if !node.is_packed() {
            p.emit(
                vec![],
                r#"
                for ($Type$ v : $this_field$) {
                  target = stream->EnsureSpace(target);
                  target = ::_pbi::WireFormatLite::Write$DeclaredType$ToArray($number$, v,
                                                                              target);
                }
                "#,
            );
            return;
        }
        if fixed_size(node.kind()).is_some() {
            p.emit(
                vec![],
                r#"
                if (this_._internal_$name$_size() > 0) {
                  target = stream->WriteFixedPacked($number$, this_._internal_$name$(), target);
                }
                "#,
            );
            return;
        }
        let write_byte_size = |p: &mut Printer| {
            if self.has_cached_size {
                p.emit(vec![], "this_._impl_.$_cached_size_$.Get();");
            } else {
                p.emit(
                    vec![],
                    r#"
                    ::_pbi::WireFormatLite::$DeclaredType$Size(
                        this_._internal_$name$());
                    "#,
                );
            }
        };
        p.emit(
            vec![call("byte_size", write_byte_size)],
            r#"
            {
              int byte_size = $byte_size$;
              if (byte_size > 0) {
                target = stream->Write$DeclaredType$Packed(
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
                total_size +=
                    ::_pbi::WireFormatLite::$DeclaredType$SizeWithPackedTagSize(
                        this_._internal_$name$(), $kTagBytes$,
                        this_._impl_.$_cached_size_$);
                "#,
            );
            return;
        }
        p.emit(
            vec![
                call("data_size", |p| self.write_data_size(p)),
                call("tag_size", |p| self.write_tag_size(p)),
            ],
            r#"
            ::size_t data_size = $data_size$;
            ::size_t tag_size = $tag_size$;
            total_size += tag_size + data_size;
            "#,
        );
    }
}
