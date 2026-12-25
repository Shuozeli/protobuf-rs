//! Messages and groups.

use crate::analyzer::pool::ValueKind;
use crate::generator::{call, sub, Printer};
use crate::schema::FieldType;

use super::{Base, FieldCode};
use crate::languages::cpp::field_traits::RepeatedType;
use crate::languages::cpp::variable::{self, variable, Variable};

/// From this many messages in a oneof on, their members share one type, so
/// that the compiler can merge the code for them.
const MANY_MESSAGES_IN_ONEOF: usize = 3;

fn variables(base: &Base, use_base_class: bool) -> Vec<Variable> {
    let context = base.context;
    let node = base.node();
    let Some(message) = node.message_type else {
        return Vec::new();
    };
    let member = base.member();
    let class = context.qualified_class_name(message);
    let globals = context.qualified_globals_name(message);
    let is_weak = context.is_implicit_weak(base.id);
    let base_class = if context.has_descriptor_methods(node.file) {
        "::google::protobuf::Message"
    } else {
        "::google::protobuf::MessageLite"
    };
    let cast_to_base = format!("reinterpret_cast<{base_class}*>");
    let default = format!(
        "*::google::protobuf::internal::MessageGlobalsBase::ToDefaultInstance<{class}>(&{globals})"
    );
    let strong_reference =
        format!("::google::protobuf::internal::StrongPointer<decltype({globals})*, &{globals}>();");
    let if_weak = |text: &str| if_true(is_weak, text);
    vec![
        variable("kDefaultRef", default),
        variable("cast_to_field", if_true(use_base_class, &cast_to_base))
            .conditional_function_call(),
        variable(
            "arena_cast",
            if_true(context.is_cross_file_message(base.id), &cast_to_base),
        )
        .conditional_function_call(),
        if use_base_class {
            let cast = format!("reinterpret_cast<{class}*>({member})");
            variable("cast_field_", cast)
        } else {
            variable("cast_field_", member)
        },
        variable("Weak", if_weak("Weak")),
        variable("_weak", if_weak("_weak")),
        variable("StrongRef", if_weak(&strong_reference)).with_suffix(";"),
        if use_base_class {
            variable("MemberType", base_class)
        } else {
            variable("MemberType", &class)
        },
        variable("Submsg", class),
    ]
}

fn if_true(condition: bool, text: &str) -> String {
    if condition {
        text.to_string()
    } else {
        String::new()
    }
}

fn has_required_fields(base: &Base) -> bool {
    let message = base.node().message_type;
    message.is_some_and(|message| base.context.has_required_fields(message))
}

fn write_private_member(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
        $MemberType$* $nullable$ $name$_;
        "#,
    );
}

fn write_accessor_declarations(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
        $DEPRECATED$ [[nodiscard]] const $Submsg$& $name$() const;
        $DEPRECATED$ [[nodiscard]] $Submsg$* $nullable$ $release_name$();
        $DEPRECATED$ $Submsg$* $nonnull$ $mutable_name$();
        $DEPRECATED$ void $set_allocated_name$($Submsg$* $nullable$ value);
        $DEPRECATED$ void $unsafe_arena_set_allocated_name$($Submsg$* $nullable$ value);
        $DEPRECATED$ $Submsg$* $nullable$ $unsafe_arena_release_name$();
        "#,
    );
}

fn write_private_accessor_declarations(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
        const $Submsg$& _internal_$name$() const;
        $Submsg$* $nonnull$ _internal_mutable_$name$();
        "#,
    );
}

fn write_oneof_copy(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
        $field_$ = Super_::CopyConstruct(arena, *$from_field$);
        "#,
    );
}

fn write_message(base: &Base, p: &mut Printer) {
    if base.node().kind() == FieldType::Group {
        p.emit(
            vec![],
            r#"
            target = stream->EnsureSpace(target);
            target = $pbi$::WireFormatLite::InternalWrite$DeclaredType$(
                $number$, *$this_field$, target, stream);
            "#,
        );
    } else {
        p.emit(
            vec![],
            r#"
            {
              auto* sub = $this_field$;
              target = $pbi$::WireFormatLite::InternalWrite$DeclaredType$(
                  $number$, *sub, sub->GetCachedSize(), target, stream);
            }
            "#,
        );
    }
}

fn write_byte_size(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
        total_size +=
            $kTagBytes$ + $pbi$::WireFormatLite::$DeclaredType$Size(*$this_field$);
        "#,
    );
}

/// A message that is not in a oneof.
pub struct Singular<'c> {
    base: Base<'c>,
    has_required: bool,
    is_weak: bool,
}

impl<'c> Singular<'c> {
    pub fn new(base: Base<'c>) -> Self {
        Self {
            base,
            has_required: has_required_fields(&base),
            is_weak: base.context.is_implicit_weak(base.id),
        }
    }
}

fn write_hasbit_update(p: &mut Printer) {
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
}

impl FieldCode for Singular<'_> {
    fn base(&self) -> Base<'_> {
        self.base
    }

    fn variables(&self) -> Vec<Variable> {
        variables(&self.base, self.is_weak)
    }

    fn private_members(&self, p: &mut Printer) {
        write_private_member(p);
    }

    fn constexpr_initializer(&self, p: &mut Printer) {
        p.emit(vec![], "$name$_{nullptr}");
    }

    fn member_initializer(&self, p: &mut Printer) {
        p.emit(vec![], "$name$_{nullptr}");
    }

    fn copy_initializer(&self, p: &mut Printer) {
        p.emit(
            vec![],
            "$name$_{Super_::CopyConstruct(arena, *from.$name$_)}",
        );
    }

    fn accessor_declarations(&self, p: &mut Printer) {
        write_accessor_declarations(p);
    }

    fn private_accessor_declarations(&self, p: &mut Printer) {
        write_private_accessor_declarations(p);
    }

    fn inline_accessors(&self, p: &mut Printer) {
        variable::with(
            p,
            &[variable("release_name", self.base.release_name())],
            |p| {
                p.emit(
                    vec![call("update_hasbit", write_hasbit_update)],
                    r#"
                inline const $Submsg$& $Msg$::_internal_$name$() const {
                  $pbi$::TSanRead(&_impl_);
                  $StrongRef$;
                  const $Submsg$* p = $cast_field_$;
                  return p != nullptr ? *p : $kDefaultRef$;
                }
                inline const $Submsg$& $Msg$::$name$() const ABSL_ATTRIBUTE_LIFETIME_BOUND {
                  $annotate_get$;
                  // @@protoc_insertion_point(field_get:$pkg.Msg.field$)
                  return _internal_$name$();
                }
                inline void $Msg$::unsafe_arena_set_allocated_$name$(
                    $Submsg$* $nullable$ value) {
                  $pbi$::TSanWrite(&_impl_);
                  if (!$pbi$::HasArena(*this)) {
                    delete reinterpret_cast<$pb$::MessageLite*>($field_$);
                  }
                  $field_$ = reinterpret_cast<$MemberType$*>(value);
                  $update_hasbit$;
                  $annotate_set$;
                  // @@protoc_insertion_point(field_unsafe_arena_set_allocated:$pkg.Msg.field$)
                }
                inline $Submsg$* $nullable$ $Msg$::$release_name$() {
                  $pbi$::TSanWrite(&_impl_);
                  $StrongRef$;
                  $annotate_release$;

                  $clear_hasbit$;
                  $Submsg$* released = $cast_field_$;
                  $field_$ = nullptr;
                  if ($pbi$::DebugHardenForceCopyInRelease()) {
                    auto* old = reinterpret_cast<$pb$::MessageLite*>(released);
                    released = $pbi$::DuplicateIfNonNull(released);
                    if (!$pbi$::HasArena(*this)) {
                      delete old;
                    }
                  } else {
                    if ($pbi$::HasArena(*this)) {
                      released = $pbi$::DuplicateIfNonNull(released);
                    }
                  }
                  return released;
                }
                inline $Submsg$* $nullable$ $Msg$::unsafe_arena_release_$name$() {
                  $pbi$::TSanWrite(&_impl_);
                  $annotate_release$;
                  // @@protoc_insertion_point(field_release:$pkg.Msg.field$)
                  $StrongRef$;

                  $clear_hasbit$;
                  $Submsg$* temp = $cast_field_$;
                  $field_$ = nullptr;
                  return temp;
                }
                inline $Submsg$* $nonnull$ $Msg$::_internal_mutable_$name$() {
                  $pbi$::TSanWrite(&_impl_);
                  $StrongRef$;
                  if ($field_$ == nullptr) {
                    auto* p = Super_::DefaultConstruct<$Submsg$>(GetArena());
                    $field_$ = reinterpret_cast<$MemberType$*>(p);
                  }
                  return $cast_field_$;
                }
                inline $Submsg$* $nonnull$ $Msg$::mutable_$name$()
                    ABSL_ATTRIBUTE_LIFETIME_BOUND {
                  $set_hasbit$;
                  $Submsg$* _msg = _internal_mutable_$name$();
                  $annotate_mutable$;
                  // @@protoc_insertion_point(field_mutable:$pkg.Msg.field$)
                  return _msg;
                }
                inline void $Msg$::set_allocated_$name$($Submsg$* $nullable$ value) {
                  $pb$::Arena* message_arena = GetArena();
                  $pbi$::TSanWrite(&_impl_);
                  if (message_arena == nullptr) {
                    delete reinterpret_cast<$pb$::MessageLite*>($field_$);
                  }

                  if (value != nullptr) {
                    $pb$::Arena* submessage_arena = $arena_cast$(value)->GetArena();
                    if (message_arena != submessage_arena) {
                      value = $pbi$::GetOwnedMessage(message_arena, value, submessage_arena);
                    }
                    $set_hasbit$;
                  } else {
                    $clear_hasbit$;
                  }

                  $field_$ = reinterpret_cast<$MemberType$*>(value);
                  $annotate_set$;
                  // @@protoc_insertion_point(field_set_allocated:$pkg.Msg.field$)
                }
                "#,
                );
            },
        );
    }

    fn clear(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            if ($field_$ != nullptr) $field_$->Clear();
            "#,
        );
    }

    fn clear_message(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $DCHK$($this_field$ != nullptr);
            $this_mutable_field$->Clear();
            "#,
        );
    }

    fn merge_requires_arena(&self) -> bool {
        true
    }

    fn merge(&self, p: &mut Printer) {
        if self.is_weak {
            p.emit(
                vec![],
                r#"
                {
                  auto*& sub = $this_mutable_field$;
                  if (sub == nullptr) sub = $from_field$->New(arena);
                  sub->CheckTypeAndMergeFrom(*$from_field$);
                }
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                $DCHK$($from_field$ != nullptr);
                {
                  auto*& sub = $this_mutable_field$;
                  if (sub == nullptr) {
                    sub = Super_::CopyConstruct(arena, *$from_field$);
                  } else {
                    sub->MergeFrom(*$from_field$);
                  }
                }
                "#,
            );
        }
    }

    fn swap(&self, p: &mut Printer) {
        p.emit(vec![], "swap($field_$, other->$field_$);\n");
    }

    fn destroy(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            delete $this_mutable_field$;
            "#,
        );
    }

    fn copy_construct(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            if (CheckHasBit(from.$has_bits_array$, $has_mask$)) {
              $this_mutable_field$ = Super_::CopyConstruct(arena, *$from_field$);
            }
            "#,
        );
    }

    fn serialize(&self, p: &mut Printer) {
        write_message(&self.base, p);
    }

    fn byte_size(&self, p: &mut Printer) {
        write_byte_size(p);
    }

    fn is_initialized(&self, p: &mut Printer) {
        if self.has_required {
            p.emit(
                vec![],
                r#"
                if (CheckHasBit(this_.$has_bits_array$, $has_mask$)) {
                  if (!$this_field$->IsInitialized()) return false;
                }
                "#,
            );
        }
    }

    fn needs_is_initialized(&self) -> bool {
        self.has_required
    }
}

pub struct Oneof<'c> {
    base: Base<'c>,
    has_required: bool,
    use_base_class: bool,
}

impl<'c> Oneof<'c> {
    pub fn new(base: Base<'c>) -> Self {
        let context = base.context;
        let oneof = base.node().containing_oneof;
        let fields = oneof.map_or(&[][..], |oneof| &context.pool[oneof].fields);
        let messages = fields
            .iter()
            .filter(|field| context.pool[**field].value_kind() == ValueKind::Message);
        let has_many_messages = messages.count() >= MANY_MESSAGES_IN_ONEOF;
        Self {
            base,
            has_required: has_required_fields(&base),
            use_base_class: context.is_implicit_weak(base.id) || has_many_messages,
        }
    }

    fn write_poison_or_clear(&self, p: &mut Printer) {
        if self.is_lite() {
            p.emit(
                vec![],
                r#"
                if ($field_$ != nullptr) {
                  $field_$->Clear();
                }
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                $pbi$::MaybePoisonAfterClear($field_$);
                "#,
            );
        }
    }

    fn is_lite(&self) -> bool {
        self.base.context.is_lite(self.base.node().file)
    }
}

impl FieldCode for Oneof<'_> {
    fn base(&self) -> Base<'_> {
        self.base
    }

    fn variables(&self) -> Vec<Variable> {
        variables(&self.base, self.use_base_class)
    }

    fn private_members(&self, p: &mut Printer) {
        write_private_member(p);
    }

    fn oneof_copy(&self, p: &mut Printer) {
        write_oneof_copy(p);
    }

    fn accessor_declarations(&self, p: &mut Printer) {
        write_accessor_declarations(p);
    }

    fn private_accessor_declarations(&self, p: &mut Printer) {
        write_private_accessor_declarations(p);
    }

    fn non_inline_accessors(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            void $Msg$::set_allocated_$name$($Submsg$* $nullable$ $name$) {
              $pb$::Arena* message_arena = GetArena();
              clear_$oneof_name$();
              if ($name$) {
                $pb$::Arena* submessage_arena = $arena_cast$($name$)->GetArena();
                if (message_arena != submessage_arena) {
                  $name$ = $pbi$::GetOwnedMessage(message_arena, $name$, submessage_arena);
                }
                set_has_$name$();
                $field_$ = $name$;
              }
              $annotate_set$;
              // @@protoc_insertion_point(field_set_allocated:$pkg.Msg.field$)
            }
            "#,
        );
    }

    fn inline_accessors(&self, p: &mut Printer) {
        variable::with(
            p,
            &[variable("release_name", self.base.release_name())],
            |p| {
                p.emit(
                    vec![],
                    r#"
                inline $Submsg$* $nullable$ $Msg$::$release_name$() {
                  $annotate_release$;
                  // @@protoc_insertion_point(field_release:$pkg.Msg.field$)
                  $StrongRef$;
                  if ($has_field$) {
                    clear_has_$oneof_name$();
                    auto* temp = $cast_field_$;
                    if ($pbi$::HasArena(*this)) {
                      temp = $pbi$::DuplicateIfNonNull(temp);
                    }
                    $field_$ = nullptr;
                    return temp;
                  } else {
                    return nullptr;
                  }
                }
                "#,
                );
            },
        );
        p.emit(
            vec![],
            r#"
            inline const $Submsg$& $Msg$::_internal_$name$() const {
              $StrongRef$;
              return $has_field$ ? static_cast<const $Submsg$&>(*$cast_field_$)
                                 : $kDefaultRef$;
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline const $Submsg$& $Msg$::$name$() const ABSL_ATTRIBUTE_LIFETIME_BOUND {
              $annotate_get$;
              // @@protoc_insertion_point(field_get:$pkg.Msg.field$)
              return _internal_$name$();
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline $Submsg$* $nullable$ $Msg$::unsafe_arena_release_$name$() {
              $annotate_release$;
              // @@protoc_insertion_point(field_unsafe_arena_release:$pkg.Msg.field$)
              $StrongRef$;
              if ($has_field$) {
                clear_has_$oneof_name$();
                auto* temp = $cast_field_$;
                $field_$ = nullptr;
                return temp;
              } else {
                return nullptr;
              }
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline void $Msg$::unsafe_arena_set_allocated_$name$(
                $Submsg$* $nullable$ value) {
              // We rely on the oneof clear method to free the earlier contents
              // of this oneof. We can directly use the pointer we're given to
              // set the new value.
              clear_$oneof_name$();
              if (value) {
                set_has_$name$();
                $field_$ = $cast_to_field$(value);
              }
              $annotate_set$;
              // @@protoc_insertion_point(field_unsafe_arena_set_allocated:$pkg.Msg.field$)
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline $Submsg$* $nonnull$ $Msg$::_internal_mutable_$name$() {
              $StrongRef$;
              if ($not_has_field$) {
                clear_$oneof_name$();
                set_has_$name$();
                $field_$ = $cast_to_field$(Super_::DefaultConstruct<$Submsg$>(GetArena()));
              }
              return $cast_field_$;
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline $Submsg$* $nonnull$ $Msg$::mutable_$name$()
                ABSL_ATTRIBUTE_LIFETIME_BOUND {
              $Submsg$* _msg = _internal_mutable_$name$();
              $annotate_mutable$;
              // @@protoc_insertion_point(field_mutable:$pkg.Msg.field$)
              return _msg;
            }
            "#,
        );
    }

    fn clear(&self, p: &mut Printer) {
        p.emit(
            vec![call("poison_or_clear", |p| self.write_poison_or_clear(p))],
            r#"
            if (!$pbi$::HasArena(*this)) {
              delete $field_$;
            } else if ($pbi$::DebugHardenClearOneofMessageOnArena()) {
              $poison_or_clear$;
            }
            "#,
        );
    }

    /// Members of a oneof are swapped together.
    fn swap(&self, _p: &mut Printer) {}

    fn copy_construct(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            if (from._internal_has_$name$()) {
              $this_mutable_field$ = Super_::CopyConstruct(arena, *$from_field$);
            }
            "#,
        );
    }

    fn is_initialized(&self, p: &mut Printer) {
        if self.has_required {
            p.emit(
                vec![],
                r#"
                if (this_.$has_field$ && !$this_field$->IsInitialized())
                  return false;
                "#,
            );
        }
    }

    fn needs_is_initialized(&self) -> bool {
        self.has_required
    }

    fn merge(&self, p: &mut Printer) {
        let merge = if self.use_base_class && self.is_lite() {
            "CheckTypeAndMergeFrom"
        } else {
            "MergeFrom"
        };
        p.emit(
            vec![sub("merge", merge)],
            r#"
            if (oneof_needs_init) {
              $this_mutable_field$ = Super_::CopyConstruct(arena, *$from_field$);
            } else {
              $this_mutable_field$->$merge$(*$from_field$);
            }
            "#,
        );
    }

    fn merge_requires_arena(&self) -> bool {
        true
    }

    fn serialize(&self, p: &mut Printer) {
        write_message(&self.base, p);
    }

    fn byte_size(&self, p: &mut Printer) {
        write_byte_size(p);
    }
}

pub struct Repeated<'c> {
    base: Base<'c>,
    repeated_type: RepeatedType,
    has_required: bool,
    is_weak: bool,
}

impl<'c> Repeated<'c> {
    pub fn new(base: Base<'c>) -> Self {
        Self {
            base,
            repeated_type: base.context.repeated_type(base.id),
            has_required: has_required_fields(&base),
            is_weak: base.context.is_implicit_weak(base.id),
        }
    }
}

impl FieldCode for Repeated<'_> {
    fn base(&self) -> Base<'_> {
        self.base
    }

    fn variables(&self) -> Vec<Variable> {
        variables(&self.base, self.is_weak)
    }

    fn private_members(&self, p: &mut Printer) {
        p.emit(
            vec![],
            "$pb$::$Weak$RepeatedPtrField< $Submsg$ > $name$_;\n",
        );
    }

    fn accessor_declarations(&self, p: &mut Printer) {
        let write_field = |p: &mut Printer| match self.repeated_type {
            RepeatedType::Legacy => {
                p.emit(
                    vec![],
                    r#"
                    [[nodiscard]] $DEPRECATED$ const $pb$::RepeatedPtrField<$Submsg$>&
                    $name$() const;
                    [[nodiscard]] $DEPRECATED$ $pb$::RepeatedPtrField<$Submsg$>* $nonnull$
                    $mutable_name$();
                    "#,
                );
            }
            RepeatedType::Proxy => {
                p.emit(
                    vec![],
                    r#"
                    [[nodiscard]] $DEPRECATED$ $pb$::RepeatedFieldProxy<const $Submsg$>
                    $name$() const;
                    [[nodiscard]] $DEPRECATED$ $pb$::RepeatedFieldProxy<$Submsg$> $mutable_name$();
                    "#,
                );
            }
        };
        p.emit(
            vec![call("decl_field_accessors", write_field)],
            r#"
            [[nodiscard]] $DEPRECATED$ const $Submsg$& $name$(int index) const;
            [[nodiscard]] $DEPRECATED$ $Submsg$* $nonnull$ $mutable_name$(int index);
            $DEPRECATED$ $Submsg$* $nonnull$ $add_name$();
            $decl_field_accessors$;
            "#,
        );
    }

    fn private_accessor_declarations(&self, p: &mut Printer) {
        let write_weak = |p: &mut Printer| {
            if self.is_weak {
                p.emit(
                    vec![],
                    r#"
                    const $pb$::WeakRepeatedPtrField<$Submsg$>& _internal_weak_$name$()
                        const;
                    $pb$::WeakRepeatedPtrField<$Submsg$>* $nonnull$ _internal_mutable_weak_$name$();
                    "#,
                );
            }
        };
        p.emit(
            vec![call("maybe_weak_internal_accessors", write_weak)],
            r#"
            const $pb$::RepeatedPtrField<$Submsg$>& $_internal_name$() const;
            $pb$::RepeatedPtrField<$Submsg$>* $nonnull$ $_internal_mutable_name$();
            $maybe_weak_internal_accessors$;
            "#,
        );
    }

    fn inline_accessors(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            inline const $Submsg$& $Msg$::$name$(int index) const
                ABSL_ATTRIBUTE_LIFETIME_BOUND {
              $annotate_get$;
              // @@protoc_insertion_point(field_get:$pkg.Msg.field$)
              $StrongRef$;
              return _internal_$name$().Get(index);
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline $Submsg$* $nonnull$ $Msg$::mutable_$name$(int index)
                ABSL_ATTRIBUTE_LIFETIME_BOUND {
              $annotate_mutable$;
              // @@protoc_insertion_point(field_mutable:$pkg.Msg.field$)
              $StrongRef$;
              return _internal_mutable_$name$()->Mutable(index);
            }
            "#,
        );
        p.emit(
            vec![],
            r#"
            inline $Submsg$* $nonnull$ $Msg$::add_$name$()
                ABSL_ATTRIBUTE_LIFETIME_BOUND {
              $pbi$::TSanWrite(&_impl_);
              $Submsg$* _add =
                  _internal_mutable_$name$()->InternalAddWithArena(
                      $pb$::MessageLite::internal_visibility(), GetArena());
              $set_hasbit$;
              $annotate_add_mutable$;
              // @@protoc_insertion_point(field_add:$pkg.Msg.field$)
              return _add;
            }
            "#,
        );
        match self.repeated_type {
            RepeatedType::Legacy => {
                p.emit(
                    vec![],
                    r#"
                    inline const $pb$::RepeatedPtrField<$Submsg$>& $Msg$::$name$() const
                        ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $annotate_list$;
                      // @@protoc_insertion_point(field_list:$pkg.Msg.field$)
                      $StrongRef$;
                      return _internal_$name$();
                    }
                    "#,
                );
                p.emit(
                    vec![],
                    r#"
                    inline $pb$::RepeatedPtrField<$Submsg$>* $nonnull$
                    $Msg$::mutable_$name$() ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $set_hasbit$;
                      $annotate_mutable_list$;
                      // @@protoc_insertion_point(field_mutable_list:$pkg.Msg.field$)
                      $StrongRef$;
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
                    inline $pb$::RepeatedFieldProxy<const $Submsg$> $Msg$::$name$() const
                        ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $annotate_list$;
                      // @@protoc_insertion_point(field_list:$pkg.Msg.field$)
                      $StrongRef$;
                      return $pbi$::RepeatedFieldProxyInternalPrivateAccessHelper<
                          const $Submsg$>::Construct(_internal_$name$());
                    }
                    "#,
                );
                p.emit(
                    vec![],
                    r#"
                    inline $pb$::RepeatedFieldProxy<$Submsg$> $Msg$::mutable_$name$()
                        ABSL_ATTRIBUTE_LIFETIME_BOUND {
                      $set_hasbit$;
                      $annotate_mutable_list$;
                      // @@protoc_insertion_point(field_mutable_list:$pkg.Msg.field$)
                      $StrongRef$;
                      $pbi$::TSanWrite(&_impl_);
                      return $pbi$::RepeatedFieldProxyInternalPrivateAccessHelper<
                          $Submsg$>::Construct(*_internal_mutable_$name$(),
                                               GetArena());
                    }
                    "#,
                );
            }
        }
        p.emit(
            vec![],
            r#"
            inline const $pb$::$Weak$RepeatedPtrField<$Submsg$>&
            $Msg$::_internal$_weak$_$name$() const {
              $pbi$::TSanRead(&_impl_);
              return $field_$;
            }
            inline $pb$::$Weak$RepeatedPtrField<$Submsg$>* $nonnull$
            $Msg$::_internal_mutable$_weak$_$name$() {
              $pbi$::TSanRead(&_impl_);
              return &$field_$;
            }
            "#,
        );
        if self.is_weak {
            p.emit(
                vec![],
                r#"
                inline const $pb$::RepeatedPtrField<$Submsg$>&
                $Msg$::_internal_$name$() const {
                  return _internal_weak_$name$().weak;
                }
                inline $pb$::RepeatedPtrField<$Submsg$>* $nonnull$
                $Msg$::_internal_mutable_$name$() {
                  return &_internal_mutable_weak_$name$()->weak;
                }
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
            this_._internal_mutable$_weak$_$name$()->InternalMergeFromWithArena(
                $pb$::MessageLite::internal_visibility(), arena,
                from._internal$_weak$_$name$());
            "#,
        );
    }

    fn merge_requires_arena(&self) -> bool {
        true
    }

    fn swap(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            $field_$.InternalSwap(&other->$field_$);
            "#,
        );
    }

    fn serialize(&self, p: &mut Printer) {
        let write_field = |p: &mut Printer| {
            if self.base.node().kind() == FieldType::Group {
                p.emit(
                    vec![],
                    r#"
                    target = stream->EnsureSpace(target);
                    target = $pbi$::WireFormatLite::InternalWrite$DeclaredType$(
                        $number$, sub, target, stream);
                    "#,
                );
            } else {
                p.emit(
                    vec![],
                    r#"
                    target = $pbi$::WireFormatLite::InternalWrite$DeclaredType$(
                        $number$, sub, sub.GetCachedSize(), target, stream);
                    "#,
                );
            }
        };
        p.emit(
            vec![call("serialize_field", write_field)],
            r#"
            for (const auto& sub : $this_field$) {
              $serialize_field$;
            }
            "#,
        );
    }

    fn byte_size(&self, p: &mut Printer) {
        p.emit(
            vec![],
            r#"
            total_size += $kTagBytes$UL * this_._internal_$name$_size();
            for (const auto& msg : this_._internal$_weak$_$name$()) {
              total_size += $pbi$::WireFormatLite::$DeclaredType$Size(msg);
            }
            "#,
        );
    }

    fn is_initialized(&self, p: &mut Printer) {
        if !self.has_required {
            return;
        }
        if self.is_weak {
            p.emit(
                vec![],
                r#"
                if (!$pbi$::AllAreInitializedWeak($this_field$.weak)) return false;
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                if (!$pbi$::AllAreInitialized(this_._internal_$name$()))
                  return false;
                "#,
            );
        }
    }

    fn needs_is_initialized(&self) -> bool {
        self.has_required
    }
}
