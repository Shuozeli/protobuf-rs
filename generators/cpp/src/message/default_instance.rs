//! The default instance of a message and what it needs.

use protoc_rs_generator::{call, sub, Printer};

use super::MessageGenerator;

impl MessageGenerator<'_> {
    fn write_internal_class(&self, p: &mut Printer) {
        let write_oneof = |p: &mut Printer| {
            if !self.oneofs().is_empty() {
                p.emit(
                    vec![],
                    r#"
                    static constexpr ::int32_t kOneofCaseOffset =
                        PROTOBUF_FIELD_OFFSET($classtype$, $oneof_case$);
                    "#,
                );
            }
        };
        let write_required = |p: &mut Printer| {
            if self.has_required_fields() {
                p.emit(
                    vec![sub("check_bit_mask", self.missing_required_condition())],
                    r#"
                    static bool MissingRequiredFields(const HasBits& has_bits) {
                      return $check_bit_mask$;
                    }
                    "#,
                );
            }
        };
        p.emit(
            vec![
                call("has_bit", |p| self.write_hasbit_type(p)),
                call("oneof", write_oneof),
                call("required", write_required),
            ],
            r#"
            class $Msg$::_Internal {
             public:
              $has_bit$;
              $oneof$;
              $required$;

              static constexpr $Msg$::ParseTableT_ GenerateParseTable(
                  const $pbi$::ClassData* $nonnull$ class_data);
              static constexpr auto GenerateClassData();

              static void* $nonnull$ PlacementNew(const void* $nonnull$,
                                                  void* $nonnull$ mem,
                                                  $pb$::Arena* $nullable$ arena);
              static constexpr auto NewImpl();
            };
            "#,
        );
    }

    /// Writes the definitions that have to come before all functions.
    pub fn write_default_instance(&self, p: &mut Printer) {
        if !self.context.generates_class(self.id) {
            return;
        }
        self.with_variables(p, |p| {
            if self.is_map_entry() {
                self.write_map_entry_class(p);
            } else {
                self.write_internal_class(p);
            }
            p.print_raw("\n");
            self.parse_table.write_table(p);
            p.print_raw("\n");
            self.write_constexpr_constructor(p);
            p.emit(
                vec![],
                r#"
                inline void* $nonnull$ $Msg$::_Internal::PlacementNew(
                    const void* $nonnull$, void* $nonnull$ mem,
                    $pb$::Arena* $nullable$ arena) {
                  return ::new (mem) $Msg$(arena);
                }
                "#,
            );
            self.write_message_creator(p);
            self.write_class_data(p);
            self.write_globals(p);
        });
    }

    fn write_globals(&self, p: &mut Printer) {
        // The one of `FileDescriptorProto` is used very early.
        let is_file_descriptor = self.context.declares_file_descriptor(self.node().file);
        let write_constexpr = |p: &mut Printer| {
            if is_file_descriptor {
                p.emit(
                    vec![],
                    r#"
                    #if defined(PROTOBUF_CONSTINIT_DEFAULT_INSTANCES)
                    constexpr
                    #endif  // PROTOBUF_CONSTINIT_DEFAULT_INSTANCES
                    "#,
                );
            } else {
                p.emit(vec![], "constexpr");
            }
        };
        let write_default = |p: &mut Printer| {
            if is_file_descriptor {
                p.emit(
                    vec![],
                    r#"
                    #if defined(PROTOBUF_CONSTINIT_DEFAULT_INSTANCES)
                    _default(::_pbi::ConstantInitialized{}, GetClassData()),
                    #endif  // PROTOBUF_CONSTINIT_DEFAULT_INSTANCES
                    "#,
                );
            } else {
                p.emit(
                    vec![],
                    r#"
                    _default(::_pbi::ConstantInitialized{}, GetClassData()),
                    "#,
                );
            }
        };
        let write_init = |p: &mut Printer| {
            if is_file_descriptor {
                p.emit(
                    vec![],
                    r#"
                    #if !defined(PROTOBUF_CONSTINIT_DEFAULT_INSTANCES)
                    void Init() {
                      ::new (this) $globals_type$();
                      ::new (&_default) $Msg$(::_pbi::ConstantInitialized{}, GetClassData());
                    }
                    #endif  // !PROTOBUF_CONSTINIT_DEFAULT_INSTANCES
                    "#,
                );
            }
        };
        let (section, qualifier) = if is_file_descriptor {
            ("", "")
        } else {
            ("PROTOBUF_MESSAGE_GLOBALS_SECTION(.data.rel.ro)", "const")
        };
        p.emit(
            vec![
                call("constexpr", write_constexpr),
                call("default_init", write_default),
                call("file_descriptor_proto_init", write_init),
                sub("SECTION", section),
                sub("const", qualifier),
            ],
            r#"
            struct $globals_type$ : ::_pbi::MessageGlobalsBase {
              $constexpr$ $globals_type$()
                  : MessageGlobalsBase(
                        ::_pbi::PrivateAccess::GenerateClassData<$Msg$>()),
                    $default_init$ _table(
                        ::_pbi::PrivateAccess::GenerateParseTable<$Msg$>(
                            GetClassData())) {}
              $file_descriptor_proto_init$;
              ~$globals_type$() {}
              union {
                alignas(::_pbi::kMaxMessageAlignment) $Msg$ _default;
              };
              decltype(::_pbi::PrivateAccess::GenerateParseTable<$Msg$>(
                  ::std::declval<const ::_pbi::ClassData*>())) _table;
            };
            static_assert(PROTOBUF_FIELD_OFFSET($globals_type$, _default) ==
                          ::_pbi::MessageGlobalsBase::OffsetToDefault());

            PROTOBUF_ATTRIBUTE_NO_DESTROY PROTOBUF_CONSTINIT$ dllexport_decl$
                PROTOBUF_ATTRIBUTE_INIT_PRIORITY1 $const $$globals_type$ $globals$
                    $SECTION$;
            "#,
        );
        if self.context.options.implicit_weak_fields {
            let pointer = format!("{}ptr_", self.context.globals_name(self.id));
            p.emit(
                vec![sub("ptr", pointer)],
                r#"
                PROTOBUF_CONSTINIT const void* $ptr$ = &$globals$;
                "#,
            );
        }
    }
}
