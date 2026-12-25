//! Constructors and destructors.

use crate::analyzer::pool::{FieldId, ValueKind};
use crate::generator::{call, sub, Printer};

use super::presence::HasbitReader;
use super::MessageGenerator;
use crate::languages::cpp::variable;

/// What the members are initialized with.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Initializer {
    Constant,
    Default,
    Copy,
}

/// Writes the separators of an initializer list.
struct MemberSeparator {
    is_empty: bool,
}

impl MemberSeparator {
    fn write(&mut self, p: &mut Printer) {
        if self.is_empty {
            p.format(": ", &[]);
            p.indent();
            self.is_empty = false;
        } else {
            p.format(",\n", &[]);
        }
    }
}

impl MessageGenerator<'_> {
    pub(super) fn needs_arena_destructor(&self) -> bool {
        self.fields
            .values()
            .any(|field| field.needs_arena_destructor())
    }

    /// Joins neighbouring members and calls a function with the first and the
    /// last one of each run.
    fn write_runs(
        &self,
        p: &mut Printer,
        in_run: impl Fn(FieldId) -> bool,
        write_run: impl Fn(&mut Printer, FieldId, FieldId),
        mut write_other: impl FnMut(&mut Printer, FieldId),
    ) {
        let mut run: Option<(FieldId, FieldId)> = None;
        for id in &self.layout.order {
            if in_run(*id) {
                let first = run.map_or(*id, |(first, _)| first);
                run = Some((first, *id));
                continue;
            }
            if let Some((first, last)) = run.take() {
                write_run(p, first, last);
            }
            write_other(p, *id);
        }
        if let Some((first, last)) = run {
            write_run(p, first, last);
        }
    }

    fn write_zero_initialization(&self, p: &mut Printer) {
        let write_run = |p: &mut Printer, first: FieldId, last: FieldId| {
            if first == last {
                p.emit(
                    vec![sub("field_", self.context.field_member(first))],
                    r#"
                    $field_$ = {};
                    "#,
                );
                return;
            }
            p.emit(
                vec![
                    sub("first", self.context.field_name(first)),
                    sub("last", self.context.field_name(last)),
                    sub("Impl", "Impl_"),
                    sub("impl", "_impl_"),
                ],
                r#"
                ::memset(reinterpret_cast<char*>(&$impl$) +
                             offsetof($Impl$, $first$_),
                         0,
                         offsetof($Impl$, $last$_) -
                             offsetof($Impl$, $first$_) +
                             sizeof($Impl$::$last$_));
                "#,
            );
        };
        let is_zero = |id| self.field(id).has_trivial_zero_default();
        self.write_runs(p, is_zero, write_run, |_, _| {});
    }

    fn write_initializers(&self, p: &mut Printer, initializer: Initializer) {
        p.indent();
        let mut separator = MemberSeparator { is_empty: true };
        if self.has_extension_ranges() && initializer != Initializer::Constant {
            separator.write(p);
            p.emit(
                vec![],
                r#"
                _extensions_ {}
                "#,
            );
        }
        if self.layout.has_hasbits() && initializer == Initializer::Copy {
            separator.write(p);
            p.format("_has_bits_{from._has_bits_}", &[]);
        }
        for id in &self.layout.order {
            let field = self.field(*id);
            match initializer {
                Initializer::Constant => {
                    separator.write(p);
                    field.constexpr_initializer(p);
                }
                Initializer::Default if !field.has_trivial_zero_default() => {
                    separator.write(p);
                    field.member_initializer(p);
                }
                Initializer::Copy if !field.has_trivial_value() => {
                    separator.write(p);
                    field.copy_initializer(p);
                }
                _ => {}
            }
        }
        let oneofs = self.oneofs();
        for oneof in &oneofs {
            separator.write(p);
            p.format("$1$_{}", &[self.oneof_name(*oneof)]);
        }
        if !oneofs.is_empty() {
            separator.write(p);
            let mut cases = String::new();
            if initializer == Initializer::Copy {
                let case = |index| format!("from._oneof_case_[{index}]");
                cases = (0..oneofs.len()).map(case).collect::<Vec<_>>().join(", ");
            }
            p.format("_oneof_case_{$1$}", &[&cases]);
        }
        if !separator.is_empty {
            p.outdent();
        }
        p.outdent();
    }

    pub(super) fn write_constexpr_constructor(&self, p: &mut Printer) {
        if self.is_map_entry() || self.has_simple_base_class() {
            p.emit(
                vec![],
                r#"
                template <typename>
                constexpr $Msg$::$Msg$(::_pbi::ConstantInitialized,
                                       const ::_pbi::ClassData* $nonnull$ class_data)
                    : Super_(
#if defined(PROTOBUF_CUSTOM_VTABLE)
                          class_data
#endif  // PROTOBUF_CUSTOM_VTABLE
                      ) {
                }
                "#,
            );
            return;
        }
        p.print_raw("\n");
        p.emit(
            vec![call("init", |p| {
                self.write_initializers(p, Initializer::Constant);
            })],
            r#"
            inline constexpr $Msg$::Impl_::Impl_(
                [[maybe_unused]] $pbi$::InternalVisibility visibility,
                ::_pbi::ConstantInitialized) noexcept
                $init$ {}
            "#,
        );
        p.print_raw("\n");
        p.emit(
            vec![],
            r#"
            template <typename>
            constexpr $Msg$::$Msg$(::_pbi::ConstantInitialized,
                                   const ::_pbi::ClassData* $nonnull$ class_data)
                : Super_(
#if defined(PROTOBUF_CUSTOM_VTABLE)
                      class_data
#endif  // PROTOBUF_CUSTOM_VTABLE
                      ),
                  _impl_(internal_visibility(), ::_pbi::ConstantInitialized()) {
            }
            "#,
        );
    }

    fn write_shared_constructor(&self, p: &mut Printer) {
        p.emit(
            vec![
                call("init_impl", |p| {
                    self.write_initializers(p, Initializer::Default)
                }),
                call("zero_init", |p| self.write_zero_initialization(p)),
            ],
            r#"
            PROTOBUF_NDEBUG_INLINE $Msg$::Impl_::Impl_(
                [[maybe_unused]] $pbi$::InternalVisibility visibility,
                [[maybe_unused]] $pb$::Arena* $nullable$ arena)
                $init_impl$ {}

            inline void $Msg$::SharedCtor(::_pb::Arena* $nullable$ arena) {
              new (&_impl_) Impl_(internal_visibility(), arena);
              $zero_init$;
            }
            "#,
        );
    }

    fn write_shared_destructor(&self, p: &mut Printer) {
        let write_fields = |p: &mut Printer| {
            for id in &self.layout.order {
                self.field(*id).destroy(p);
            }
        };
        let write_oneofs = |p: &mut Printer| {
            for oneof in self.oneofs() {
                p.emit(
                    vec![sub("name", self.oneof_name(oneof))],
                    r#"
                    if (this_.has_$name$()) {
                      this_.clear_$name$();
                    }
                    "#,
                );
            }
        };
        p.emit(
            vec![
                call("has_bit_consistency", |p| {
                    self.write_hasbit_check(p, "this_.")
                }),
                call("field_dtors", write_fields),
                call("oneof_field_dtors", write_oneofs),
                call("impl_dtor", |p| p.format("this_._impl_.~Impl_();\n", &[])),
            ],
            r#"
            PROTOBUF_NO_CUSTOM_VTABLE_INLINE void $Msg$::SharedDtor(
                MessageLite& self) {
              $Msg$& this_ = static_cast<$Msg$&>(self);
              $has_bit_consistency$;
              this_._internal_metadata_.Delete<$unknown_fields_type$>();
              $DCHK$(!::_pbi::HasArena(this_));
              $field_dtors$;
              $oneof_field_dtors$;
              $impl_dtor$;
            }
            "#,
        );
    }

    fn write_arena_destructor(&self, p: &mut Printer) {
        let write_fields = |p: &mut Printer| {
            for id in &self.layout.order {
                self.field(*id).destroy_on_arena(p);
            }
        };
        let write_oneofs = |p: &mut Printer| {
            for oneof in self.oneofs() {
                for id in self.oneof_fields(oneof) {
                    self.field(*id).destroy_on_arena(p);
                }
            }
        };
        p.emit(
            vec![
                call("field_dtors", write_fields),
                call("oneof_field_dtors", write_oneofs),
            ],
            r#"
            void $Msg$::ArenaDtor(void* $nonnull$ object) {
              $Msg$& this_ = *reinterpret_cast<$Msg$*>(object);
              $field_dtors$;
              $oneof_field_dtors$;
            }
            "#,
        );
    }

    /// Copies the members that the initializer list of `Impl_` leaves out.
    fn write_member_copies(&self, p: &mut Printer) {
        let write_run = |p: &mut Printer, first: FieldId, last: FieldId| {
            if first == last {
                variable::with(p, self.field(first).variables(), |p| {
                    p.emit(
                        vec![],
                        r#"
                        $field_$ = $from_field$;
                        "#,
                    );
                });
                return;
            }
            p.emit(
                vec![
                    sub("first", self.context.field_name(first)),
                    sub("last", self.context.field_name(last)),
                ],
                r#"
                ::memcpy(reinterpret_cast<char*>(&_impl_) +
                             offsetof(Impl_, $first$_),
                         reinterpret_cast<const char*>(&from._impl_) +
                             offsetof(Impl_, $first$_),
                         offsetof(Impl_, $last$_) -
                             offsetof(Impl_, $first$_) +
                             sizeof(Impl_::$last$_));
                "#,
            );
        };
        let is_message = |id: FieldId| self.context.pool[id].value_kind() == ValueKind::Message;
        let in_run = |id| self.field(id).has_trivial_value() && !is_message(id);
        let mut reader = HasbitReader::new("cached_has_bits = _impl_._has_bits_[$index$];\n");
        let write_message = |p: &mut Printer, id: FieldId| {
            if !self.field(id).has_trivial_value() {
                return;
            }
            if reader.is_first() {
                p.format("::uint32_t ", &[]);
            }
            reader.read(p, self.layout.hasbit_word(id));
            variable::with(p, self.field(id).variables(), |p| {
                p.emit(
                    vec![sub("has_msg", self.hasbit_condition(id))],
                    r#"
                    $field_$ = ($has_msg$)
                                   ? Super_::CopyConstruct(arena, *$from_field$)
                                   : nullptr;
                    "#,
                );
            });
        };
        self.write_runs(p, in_run, write_run, write_message);
    }

    fn write_oneof_copies(&self, p: &mut Printer) {
        for oneof in self.oneofs() {
            let name = self.oneof_name(oneof);
            let write_cases = |p: &mut Printer| {
                for id in self.oneof_fields(oneof) {
                    p.emit(
                        vec![
                            sub("Name", self.camel_case_name(*id)),
                            call("body", |p| self.field(*id).oneof_copy(p)),
                        ],
                        r#"
                        case k$Name$:
                          $body$;
                          break;
                        "#,
                    );
                }
            };
            p.emit(
                vec![
                    sub("name", name),
                    sub("NAME", name.to_ascii_uppercase()),
                    call("cases", write_cases),
                ],
                r#"
                switch ($name$_case()) {
                  case $NAME$_NOT_SET:
                    break;
                    $cases$;
                }
                "#,
            );
        }
    }

    fn write_copy_body(&self, p: &mut Printer) {
        if self.has_extension_ranges() {
            p.emit(
                vec![],
                r#"
                _impl_._extensions_.MergeFrom(arena, this, from._impl_._extensions_,
                                              from.GetArena());
                "#,
            );
        }
        p.emit(
            vec![
                call("copy_fields", |p| self.write_member_copies(p)),
                call("copy_oneof_fields", |p| self.write_oneof_copies(p)),
            ],
            r#"
            $copy_fields$;
            $copy_oneof_fields$;
            "#,
        );
    }

    fn write_copy_constructor(&self, p: &mut Printer) {
        let has_simple_base = self.has_simple_base_class();
        if !has_simple_base {
            p.emit(
                vec![call("init", |p| {
                    self.write_initializers(p, Initializer::Copy);
                })],
                r#"
                PROTOBUF_NDEBUG_INLINE $Msg$::Impl_::Impl_(
                    [[maybe_unused]] $pbi$::InternalVisibility visibility,
                    [[maybe_unused]] $pb$::Arena* $nullable$ arena, const Impl_& from,
                    [[maybe_unused]] const $classtype$& from_msg)
                    $init$ {}
                "#,
            );
            p.print_raw("\n");
        }
        p.emit(
            vec![
                call("copy_construct_impl", |p| {
                    if !has_simple_base {
                        p.emit(
                            vec![],
                            r#"
                            new (&_impl_) Impl_(internal_visibility(), arena, from._impl_, from);
                            "#,
                        );
                    }
                }),
                call("copy_init_fields", |p| self.write_copy_body(p)),
                call("maybe_register_arena_dtor", |p| {
                    self.write_arena_registration(p);
                }),
            ],
            r#"
            $Msg$::$Msg$(
                $pb$::Arena* $nullable$ arena,
                const $Msg$& from)
#if defined(PROTOBUF_CUSTOM_VTABLE)
                : Super_(arena, &$globals$.class_data) {

#else   // PROTOBUF_CUSTOM_VTABLE
                : Super_(arena) {
#endif  // PROTOBUF_CUSTOM_VTABLE
              $Msg$& this_ [[maybe_unused]] = *this;
              _internal_metadata_.MergeFrom<$unknown_fields_type$>(
                  from._internal_metadata_);
              $copy_construct_impl$;
              $copy_init_fields$;
              $maybe_register_arena_dtor$;

              // @@protoc_insertion_point(copy_constructor:$full_name$)
            }
            "#,
        );
    }

    fn write_arena_registration(&self, p: &mut Printer) {
        if self.needs_arena_destructor() {
            p.emit(
                vec![],
                r#"
                if (arena != nullptr) {
                  arena->OwnCustomDestructor(this, &$Msg$::ArenaDtor);
                }
                "#,
            );
        }
    }

    /// Whether the default copy constructor of `Impl_` is right.
    fn has_trivial_copy(&self) -> bool {
        let mut fields = self.fields.values();
        !self.has_simple_base_class()
            && !self.has_extension_ranges()
            && fields.all(|field| field.has_trivial_copy())
    }

    pub(super) fn write_structors(&self, p: &mut Printer) {
        let has_simple_base = self.has_simple_base_class();
        let write_body = |p: &mut Printer| {
            if !has_simple_base {
                p.emit(vec![], "SharedCtor(arena);");
                self.write_arena_registration(p);
            }
        };
        p.emit(
            vec![call("ctor_body", write_body)],
            r#"
            $Msg$::$Msg$($pb$::Arena* $nullable$ arena)
#if defined(PROTOBUF_CUSTOM_VTABLE)
                : Super_(arena, &$globals$.class_data) {
#else   // PROTOBUF_CUSTOM_VTABLE
                : Super_(arena) {
#endif  // PROTOBUF_CUSTOM_VTABLE
              $ctor_body$;
              // @@protoc_insertion_point(arena_constructor:$full_name$)
            }
            "#,
        );

        if self.context.uses_implicit_weak_fields(self.node().file) {
            p.emit(
                vec![],
                r#"
                $Msg$::$Msg$(
                    $pb$::Arena* $nullable$ arena, const $Msg$& from)
                    : $Msg$(arena) {
                  MergeFrom(from);
                }
                "#,
            );
        } else if self.has_trivial_copy() {
            p.emit(
                vec![],
                r#"
                $Msg$::$Msg$(
                    $pb$::Arena* $nullable$ arena, const $Msg$& from)
#if defined(PROTOBUF_CUSTOM_VTABLE)
                    : Super_(arena, &$globals$.class_data),
#else   // PROTOBUF_CUSTOM_VTABLE
                    : Super_(arena),
#endif  // PROTOBUF_CUSTOM_VTABLE
                      _impl_(from._impl_) {
                  _internal_metadata_.MergeFrom<$unknown_fields_type$>(
                      from._internal_metadata_);
                }
                "#,
            );
        } else {
            self.write_copy_constructor(p);
        }
        if !has_simple_base {
            self.write_shared_constructor(p);
            p.emit(
                vec![],
                r#"
                $Msg$::~$Msg$() {
                  // @@protoc_insertion_point(destructor:$full_name$)
                  SharedDtor(*this);
                }
                "#,
            );
            self.write_shared_destructor(p);
        }
        if self.needs_arena_destructor() {
            self.write_arena_destructor(p);
        }
    }
}
