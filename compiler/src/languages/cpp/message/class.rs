//! The definition of the class of a message.

use crate::analyzer::pool::Element;
use crate::generator::{call, sub, Printer};

use super::MessageGenerator;
use crate::languages::cpp::enum_type::EnumGenerator;
use crate::languages::cpp::extension::ExtensionGenerator;
use crate::languages::cpp::field_traits::{declared_type, primitive_type};
use crate::languages::cpp::names::camel_case;

impl MessageGenerator<'_> {
    /// Writes the class of a map entry, which is only used in the source file.
    pub(super) fn write_map_entry_class(&self, p: &mut Printer) {
        let pool = self.context.pool;
        let fields = &self.node().fields;
        let (key, value) = (&pool[fields[0]], &pool[fields[1]]);
        let value_type = match (value.message_type, value.enum_type) {
            (Some(_), _) => "::google::protobuf::Message".to_string(),
            (None, Some(id)) => self.context.qualified_enum_name(id),
            (None, None) => primitive_type(value.value_kind()).to_string(),
        };
        let wire_type = |kind| format!("TYPE_{}", declared_type(kind).to_ascii_uppercase());
        p.emit(
            vec![
                sub("key_cpp", primitive_type(key.value_kind())),
                sub("val_cpp", value_type),
                sub("key_wire_type", wire_type(key.kind())),
                sub("val_wire_type", wire_type(value.kind())),
                call("alias_parse_table_type", |p| self.parse_table.write_type(p)),
            ],
            r#"
            class $unused $$Msg$ final
                : public $pbi$::MapEntry<$key_cpp$, $val_cpp$,
                                         $pbi$::WireFormatLite::$key_wire_type$,
                                         $pbi$::WireFormatLite::$val_wire_type$> {
              using Super_ =
                  $pbi$::MapEntry<$key_cpp$, $val_cpp$,
                                  $pbi$::WireFormatLite::$key_wire_type$,
                                  $pbi$::WireFormatLite::$val_wire_type$>;

             public:
              $Msg$();
              template <typename = void>
              explicit constexpr $Msg$($pbi$::ConstantInitialized,
                                       const $pbi$::ClassData* $nonnull$
                                           class_data);
              explicit $Msg$($pb$::Arena* $nullable$ arena);


             private:
              friend class $pb$::MessageLite;
              friend struct ::$tablename$;
              friend $pbi$::PrivateAccess;
              friend $globals_type$;

              $alias_parse_table_type$;

              class _Internal;

              const $pbi$::ClassData* $nonnull$ GetClassData() const PROTOBUF_FINAL;
            };
            "#,
        );
        let write_hasbit_type = |p: &mut Printer| self.write_hasbit_type(p);
        p.emit(
            vec![call("has_bit", write_hasbit_type)],
            r#"
            class $Msg$::_Internal {
             public:
              $has_bit$;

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

    pub(super) fn write_hasbit_type(&self, p: &mut Printer) {
        if self.layout.has_hasbits() {
            p.emit(
                vec![],
                r#"
                using HasBits = decltype(::std::declval<$Msg$>().$has_bits$);
                static constexpr ::int32_t kHasBitsOffset =
                    8 * PROTOBUF_FIELD_OFFSET($Msg$, _impl_._has_bits_);
                "#,
            );
        }
    }

    pub fn write_class_definition(&self, p: &mut Printer) {
        if self.is_map_entry() {
            return;
        }
        let annotation = self.context.annotation(Element::Message(self.id), None);
        self.with_variables(p, |p| {
            p.with_annotations(vec![("Msg", annotation)], |p| self.write_class(p));
        });
    }

    fn write_class(&self, p: &mut Printer) {
        p.emit(
            vec![
                sub("superclass", self.superclass()),
                call("decl_dtor", |p| {
                    if !self.has_simple_base_class() {
                        p.emit(
                            vec![],
                            r#"
                            ~$Msg$() PROTOBUF_FINAL;
                            "#,
                        );
                    }
                }),
                call("descriptor_accessor", |p| {
                    self.write_descriptor_accessor(p);
                }),
                call("get_descriptor", |p| {
                    self.write_descriptor_getters(p);
                }),
                call("decl_oneof", |p| self.write_oneof_cases(p)),
                sub("index_in_file_messages", self.index),
                call("decl_any_methods", |p| {
                    if self.context.is_any(self.id) {
                        self.write_any_class_methods(p);
                    }
                }),
                call("generated_methods", |p| self.write_method_declarations(p)),
                call("internal_field_number", |p| self.write_field_count(p)),
                call("decl_non_simple_base", |p| {
                    if !self.has_simple_base_class() {
                        p.emit(
                            vec![],
                            r#"
                            $nodiscard $int GetCachedSize() const {
                              return $cached_size$.Get();
                            }

                            private:
                            void SharedCtor($pb$::Arena* $nullable$ arena);
                            static void SharedDtor(MessageLite& self);
                            void InternalSwap($Msg$* $nonnull$ other);
                            "#,
                        );
                    }
                }),
                call("arena_dtor", |p| {
                    if self.needs_arena_destructor() {
                        p.emit(
                            vec![],
                            r#"
                            private:
                            static void ArenaDtor(void* $nonnull$ object);
                            "#,
                        );
                    }
                }),
                call("get_metadata", |p| {
                    if self.has_descriptor_methods() {
                        p.emit(
                            vec![],
                            r#"
                            $nodiscard $$pb$::Metadata GetMetadata() const;
                            "#,
                        );
                    }
                }),
                call("nested_types", |p| self.write_nested_types(p)),
                call("nested_enums", |p| self.write_nested_enums(p)),
                call("decl_field_accessors", |p| {
                    self.write_accessor_declarations(p);
                }),
                call("decl_field_accessors_private_helpers", |p| {
                    self.write_private_accessor_declarations(p);
                }),
                call("decl_extension_ids", |p| self.write_nested_extensions(p)),
                call("decl_set_has", |p| self.write_oneof_setters(p)),
                call("decl_oneof_has", |p| {
                    for oneof in self.oneofs() {
                        p.emit(
                            vec![sub("oneof_name", self.oneof_name(oneof))],
                            r#"
                            [[nodiscard]] inline bool has_$oneof_name$() const;
                            inline void clear_has_$oneof_name$();
                            "#,
                        );
                    }
                }),
                call("alias_parse_table_type", |p| self.parse_table.write_type(p)),
                call("post_loop_handler", |p| {
                    if self.context.needs_post_loop_handler(self.id) {
                        p.emit(
                            vec![],
                            r#"
                            static const char* $nullable$ PostLoopHandler(
                                MessageLite* $nonnull$ msg, const char* $nullable$ ptr,
                                $pbi$::ParseContext* $nonnull$ ctx);
                            "#,
                        );
                    }
                }),
                call("decl_impl", |p| {
                    if !self.has_simple_base_class() {
                        self.write_impl_definition(p);
                    }
                }),
                sub("msg_globals", self.context.globals_name(self.id)),
            ],
            r#"
            class $dllexport_decl $ $unused $$Msg$ final : public $superclass$
            /* @@protoc_insertion_point(class_definition:$full_name$) */ {
              using Super_ = $superclass$;

             public:
              $Msg$() : $Msg$(nullptr) {}
              $decl_dtor$;

#if defined(PROTOBUF_CUSTOM_VTABLE)
              void operator delete($Msg$* $nonnull$ msg, ::std::destroying_delete_t) {
                SharedDtor(*msg);
                $pbi$::SizedDelete(msg, sizeof($Msg$));
              }
#endif

              template <typename = void>
              explicit constexpr $Msg$($pbi$::ConstantInitialized,
                                       const $pbi$::ClassData* $nonnull$
                                           class_data);

              $Msg$(const $Msg$& from) : $Msg$(nullptr, from) {}
              $Msg$($Msg$&& from) noexcept : $Msg$(nullptr, ::std::move(from)) {}
              $Msg$& operator=(const $Msg$& from) {
                CopyFrom(from);
                return *this;
              }
              $Msg$& operator=($Msg$&& from) noexcept {
                if (this == &from) return *this;
                if ($pbi$::CanMoveWithInternalSwap(GetArena(), from.GetArena())) {
                  InternalSwap(&from);
                } else {
                  CopyFrom(from);
                }
                return *this;
              }

              $nodiscard $const $unknown_fields_type$& unknown_fields() const
                  ABSL_ATTRIBUTE_LIFETIME_BOUND {
                $annotate_unknown_fields$;
                return $unknown_fields$;
              }
              $nodiscard $$unknown_fields_type$* $nonnull$ mutable_unknown_fields()
                  ABSL_ATTRIBUTE_LIFETIME_BOUND {
                $annotate_mutable_unknown_fields$;
                return $mutable_unknown_fields$;
              }

              $descriptor_accessor$;
              $get_descriptor$;
              $nodiscard $static const $Msg$& default_instance() {
                return *$pbi$::MessageGlobalsBase::ToDefaultInstance<$Msg$>(&$msg_globals$);
              }
              $decl_oneof$;
              static constexpr int kIndexInFileMessages = $index_in_file_messages$;
              $decl_any_methods$;
              friend void swap($Msg$& a, $Msg$& b) { a.Swap(&b); }
              void Swap($Msg$* $nonnull$ other) {
                if (other == this) return;
                if ($pbi$::CanUseInternalSwap(GetArena(), other->GetArena())) {
                  InternalSwap(other);
                } else {
                  $pbi$::GenericSwap(this, other);
                }
              }
              void UnsafeArenaSwap($Msg$* $nonnull$ other) {
                if (other == this) return;
                $DCHK$(GetArena() == other->GetArena());
                InternalSwap(other);
              }

              // implements Message ----------------------------------------------

              $nodiscard $$Msg$* $nonnull$
              New($pb$::Arena* $nullable$ arena = nullptr) const {
                return Super_::DefaultConstruct<$Msg$>(arena);
              }
              $generated_methods$;
              $internal_field_number$;
              $decl_non_simple_base$;

             private:
              static ::absl::string_view FullMessageName() { return "$full_name$"; }

              explicit $Msg$($pb$::Arena* $nullable$ arena);
              $Msg$($pb$::Arena* $nullable$ arena, const $Msg$& from);
              $Msg$(
                  $pb$::Arena* $nullable$ arena, $Msg$&& from) noexcept
                  : $Msg$(arena) {
                *this = ::std::move(from);
              }
              $arena_dtor$;
              const $pbi$::ClassData* $nonnull$ GetClassData() const PROTOBUF_FINAL;

             public:

              $get_metadata$;
              // nested types ----------------------------------------------------
              $nested_types$;
              $nested_enums$;

              // accessors -------------------------------------------------------
              $decl_field_accessors$;
              $decl_extension_ids$;
              // @@protoc_insertion_point(class_scope:$full_name$)
             private:
              class _Internal;
              $decl_set_has$;
              $decl_oneof_has$;
              $alias_parse_table_type$;
              $post_loop_handler$;

              friend class $pb$::MessageLite;
              friend class $pb$::Arena;
              friend $pbi$::PrivateAccess;
              template <typename T>
              friend class $pb$::Arena::InternalHelper;
              using InternalArenaConstructable_ = void;
              using DestructorSkippable_ = void;

              $decl_field_accessors_private_helpers$;

              $decl_impl$;
              friend struct ::$tablename$;
            };
            "#,
        );
    }

    fn superclass(&self) -> &'static str {
        if !self.has_descriptor_methods() {
            "::google::protobuf::MessageLite"
        } else if self.has_simple_base_class() {
            "::google::protobuf::internal::ZeroFieldsBase"
        } else {
            "::google::protobuf::Message"
        }
    }

    fn write_descriptor_getters(&self, p: &mut Printer) {
        if self.has_descriptor_methods() {
            p.emit(
                vec![],
                r#"
                $nodiscard $static const $pb$::Descriptor* $nonnull$
                GetDescriptor() {
                  return default_instance().GetMetadata().descriptor;
                }
                $nodiscard $static const $pb$::Reflection* $nonnull$ GetReflection() {
                  return default_instance().GetMetadata().reflection;
                }
                "#,
            );
        }
    }

    fn write_descriptor_accessor(&self, p: &mut Printer) {
        let options = self.node().settings.options.as_ref();
        let is_disabled = options.and_then(|o| o.no_standard_descriptor_accessor) == Some(true);
        if self.has_descriptor_methods() && !is_disabled {
            p.emit(
                vec![],
                r#"
                $nodiscard$ static const $pb$::Descriptor* $nonnull$ descriptor() {
                  return GetDescriptor();
                }
                "#,
            );
        }
    }

    fn write_oneof_cases(&self, p: &mut Printer) {
        for oneof in self.oneofs() {
            let name = self.oneof_name(oneof);
            let write_fields = |p: &mut Printer| {
                for id in self.oneof_fields(oneof) {
                    p.emit(
                        vec![
                            sub("oneof_constant", self.context.oneof_case(*id))
                                .annotated_as(self.context.annotation(Element::Field(*id), None)),
                            sub("field_number", self.context.pool[*id].number),
                        ],
                        r#"
                        $oneof_constant$ = $field_number$,
                        "#,
                    );
                }
            };
            p.emit(
                vec![
                    sub(
                        "oneof_camel_name",
                        format!("{}Case", camel_case(name, true)),
                    )
                    .annotated_as(self.context.annotation(Element::Oneof(oneof), None)),
                    call("oneof_field", write_fields),
                    sub("upper_oneof_name", name.to_ascii_uppercase()),
                ],
                r#"
                enum $oneof_camel_name$ {
                  $oneof_field$,
                  $upper_oneof_name$_NOT_SET = 0,
                };
                "#,
            );
        }
    }

    fn write_any_class_methods(&self, p: &mut Printer) {
        let write_methods = |p: &mut Printer| {
            if self.has_descriptor_methods() {
                p.emit(
                    vec![],
                    r#"
                    $nodiscard $bool PackFrom(const $pb$::Message& message) {
                      $DCHK$_NE(&message, this);
                      return $pbi$::InternalPackFrom(message, mutable_type_url(), mutable_value());
                    }
                    $nodiscard $bool
                    PackFrom(const $pb$::Message& message,
                             ::absl::string_view type_url_prefix) {
                      $DCHK$_NE(&message, this);
                      return $pbi$::InternalPackFrom(message, type_url_prefix,
                                                     mutable_type_url(),
                                                     mutable_value());
                    }
                    $nodiscard $bool UnpackTo($pb$::Message* $nonnull$ message) const {
                      return $pbi$::InternalUnpackTo(_internal_type_url(),
                                                     _internal_value(), message);
                    }
                    $nodiscard $static bool GetAnyFieldDescriptors(
                        const $pb$::Message& message,
                        const $pb$::FieldDescriptor * $nullable$ *
                            $nonnull$ type_url_field,
                        const $pb$::FieldDescriptor * $nullable$ *
                            $nonnull$ value_field);
                    template <
                        typename T,
                        class = typename std::enable_if<!std::is_convertible<
                            T, const $pb$::Message&>::value>::type>
                    $nodiscard $bool PackFrom(const T& message) {
                      return $pbi$::InternalPackFrom<T>(
                          message, mutable_type_url(), mutable_value());
                    }
                    template <
                        typename T,
                        class = typename std::enable_if<!std::is_convertible<
                            T, const $pb$::Message&>::value>::type>
                    $nodiscard $bool PackFrom(
                        const T& message, ::absl::string_view type_url_prefix) {
                      return $pbi$::InternalPackFrom<T>(message, type_url_prefix,
                                                        mutable_type_url(),
                                                        mutable_value());
                    }
                    template <
                        typename T,
                        class = typename std::enable_if<!std::is_convertible<
                            T, const $pb$::Message&>::value>::type>
                    $nodiscard $bool UnpackTo(T* $nonnull$ message) const {
                      return $pbi$::InternalUnpackTo<T>(
                          _internal_type_url(), _internal_value(), message);
                    }
                    "#,
                );
            } else {
                p.emit(
                    vec![],
                    r#"
                    template <typename T>
                    $nodiscard $bool PackFrom(const T& message) {
                      return $pbi$::InternalPackFrom(message, mutable_type_url(), mutable_value());
                    }
                    template <typename T>
                    $nodiscard $bool PackFrom(
                        const T& message, ::absl::string_view type_url_prefix) {
                      return $pbi$::InternalPackFrom(message, type_url_prefix,
                                                     mutable_type_url(),
                                                     mutable_value());
                    }
                    template <typename T>
                    $nodiscard $bool UnpackTo(T* $nonnull$ message) const {
                      return $pbi$::InternalUnpackTo(_internal_type_url(),
                                                     _internal_value(), message);
                    }
                    "#,
                );
            }
        };
        p.emit(
            vec![call("any_methods", write_methods)],
            r#"
            // implements Any
            // -----------------------------------------------

            $any_methods$;

            template <typename T>
            $nodiscard $bool Is() const {
              return $pbi$::InternalIs<T>(_internal_type_url());
            }
            $nodiscard $static bool ParseAnyTypeUrl(
                ::absl::string_view type_url,
                std::string* $nonnull$ full_type_name);
            "#,
        );
    }

    fn write_method_declarations(&self, p: &mut Printer) {
        if !self.has_generated_methods() {
            return;
        }
        if !self.has_descriptor_methods() {
            p.emit(
                vec![],
                r#"
                void CopyFrom(const $Msg$& from);
                void MergeFrom(const $Msg$& from) { $Msg$::MergeImpl(*this, from); }

                private:
                static void MergeImpl($pb$::MessageLite& to_msg,
                                      const $pb$::MessageLite& from_msg);

                public:
                "#,
            );
        } else if self.has_simple_base_class() {
            p.emit(
                vec![],
                r#"
                using Super_::CopyFrom;
                void CopyFrom(const $Msg$& from) { Super_::CopyImpl(*this, from); }
                using Super_::MergeFrom;
                void MergeFrom(const $Msg$& from) { Super_::MergeImpl(*this, from); }

                public:
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                using Super_::CopyFrom;
                void CopyFrom(const $Msg$& from);
                using Super_::MergeFrom;
                void MergeFrom(const $Msg$& from) { $Msg$::MergeImpl(*this, from); }

                private:
                static void MergeImpl($pb$::MessageLite& to_msg,
                                      const $pb$::MessageLite& from_msg);

                public:
                "#,
            );
        }
        if self.needs_is_initialized() {
            p.emit(
                vec![],
                r#"
                $nodiscard $bool IsInitialized() const {
                  return IsInitializedImpl(*this);
                }

                private:
                static bool IsInitializedImpl(const MessageLite& msg);

                public:
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                $nodiscard $bool IsInitialized() const {
                  return true;
                }
                "#,
            );
        }
        if !self.has_simple_base_class() {
            p.emit(
                vec![],
                r#"
                private:
                static void Clear($pb$::MessageLite& msg);
                $nodiscard $static::size_t ByteSizeLong(const $pb$::MessageLite& msg);
                $nodiscard $static $uint8$* $nullable$ _InternalSerialize(
                    const $pb$::MessageLite& msg, $uint8$* $nullable$ target,
                    $pb$::io::EpsCopyOutputStream* $nonnull$ stream);

                public:
#if defined(PROTOBUF_CUSTOM_VTABLE)
                ABSL_ATTRIBUTE_REINITIALIZES PROTOBUF_ALWAYS_INLINE void Clear() {
                  Clear(*this);
                }
                PROTOBUF_ALWAYS_INLINE $nodiscard $::size_t ByteSizeLong() const {
                  return ByteSizeLong(*this);
                }
                PROTOBUF_ALWAYS_INLINE $nodiscard $$uint8$* $nullable$
                _InternalSerialize($uint8$* $nullable$ target,
                                   $pb$::io::EpsCopyOutputStream* $nonnull$
                                       stream) const {
                  return _InternalSerialize(*this, target, stream);
                }
#else   // PROTOBUF_CUSTOM_VTABLE
                ABSL_ATTRIBUTE_REINITIALIZES void Clear() final;
                $nodiscard $::size_t ByteSizeLong() const final;
                $nodiscard $$uint8$* $nullable$ _InternalSerialize(
                    $uint8$* $nullable$ target,
                    $pb$::io::EpsCopyOutputStream* $nonnull$ stream) const final;
#endif  // PROTOBUF_CUSTOM_VTABLE
                "#,
            );
        }
    }

    fn write_field_count(&self, p: &mut Printer) {
        if self.context.inject_field_listener_events {
            p.emit(
                vec![sub("field_count", self.node().fields.len())],
                r#"
                static constexpr int _kInternalFieldNumber = $field_count$;
                "#,
            );
        }
    }

    fn write_nested_types(&self, p: &mut Printer) {
        for id in &self.node().nested {
            if !self.context.pool.is_map_entry(*id) {
                let annotation = || self.context.annotation(Element::Message(*id), None);
                p.emit(
                    vec![
                        sub("nested_full_name", self.context.class_name(*id))
                            .annotated_as(annotation()),
                        sub("nested_name", self.context.local_class_name(*id))
                            .annotated_as(annotation()),
                    ],
                    r#"
                    using $nested_name$ = $nested_full_name$;
                    "#,
                );
            }
        }
    }

    fn write_nested_enums(&self, p: &mut Printer) {
        for id in &self.node().enums {
            EnumGenerator::new(self.context, *id).write_symbol_imports(p);
        }
    }

    fn write_nested_extensions(&self, p: &mut Printer) {
        for id in &self.node().extensions {
            ExtensionGenerator::new(self.context, *id).write_declaration(p);
        }
    }

    fn write_oneof_setters(&self, p: &mut Printer) {
        for id in &self.node().fields {
            if self.context.real_oneof(*id).is_some() {
                p.emit(
                    vec![sub("field_name", self.context.field_name(*id))],
                    r#"
                    void set_has_$field_name$();
                    "#,
                );
            }
        }
    }

    /// Writes the struct with the members. They are in three groups: those
    /// with an alignment of 8 bytes, those of fields and those of 4 bytes.
    fn write_impl_definition(&self, p: &mut Printer) {
        let has_hasbits = self.layout.has_hasbits();
        p.emit(
            vec![
                call("extension_set", |p| {
                    if self.has_extension_ranges() {
                        p.emit(
                            vec![],
                            r#"
                            $pbi$::ExtensionSet _extensions_;
                            "#,
                        );
                    }
                }),
                call("tracker", |p| {
                    if self.context.has_tracker(self.id) {
                        p.emit(
                            vec![],
                            r#"
                            static $pb$::AccessListener<$Msg$> _tracker_;
                            static void TrackerOnGetMetadata() { $annotate_reflection$; }
                            "#,
                        );
                    }
                }),
                call("has_bits", |p| {
                    // Both are used often, so they are close together.
                    if has_hasbits {
                        p.emit(
                            vec![sub("sizeof_has_bits", self.layout.hasbit_words())],
                            r#"
                            $pbi$::HasBits<$sizeof_has_bits$> _has_bits_;
                            "#,
                        );
                        p.emit(
                            vec![],
                            r#"
                            $pbi$::CachedSize _cached_size_;
                            "#,
                        );
                    }
                }),
                call("field_members", |p| {
                    for id in &self.layout.order {
                        self.field(*id).static_members(p);
                        self.field(*id).private_members(p);
                    }
                }),
                call("secondary_field_members", |p| {
                    for id in &self.layout.order {
                        self.field(*id).secondary_private_members(p);
                    }
                }),
                call("oneof_members", |p| self.write_oneof_members(p)),
                call("cached_size_if_no_hasbits", |p| {
                    if !has_hasbits {
                        p.emit(
                            vec![],
                            r#"
                            $pbi$::CachedSize _cached_size_;
                            "#,
                        );
                    }
                }),
                call("oneof_case", |p| {
                    let count = self.oneofs().len();
                    if count != 0 {
                        p.emit(
                            vec![sub("count", count)],
                            r#"
                            $uint32$ _oneof_case_[$count$];
                            "#,
                        );
                    }
                }),
            ],
            r#"
            struct Impl_ {
              inline explicit constexpr Impl_($pbi$::InternalVisibility visibility,
                                              $pbi$::ConstantInitialized) noexcept;
              inline explicit Impl_(
                  $pbi$::InternalVisibility visibility,
                  $pb$::Arena* $nullable$ arena);
              inline explicit Impl_(
                  $pbi$::InternalVisibility visibility,
                  $pb$::Arena* $nullable$ arena, const Impl_& from,
                  const $Msg$& from_msg);
              $extension_set$;
              $tracker$;
              $has_bits$;
              $field_members$;
              $oneof_members$;
              $cached_size_if_no_hasbits$;
              $oneof_case$;
              $secondary_field_members$;
              PROTOBUF_TSAN_DECLARE_MEMBER
            };
            union { Impl_ _impl_; };
            "#,
        );
    }

    fn write_oneof_members(&self, p: &mut Printer) {
        for oneof in self.oneofs() {
            let name = self.oneof_name(oneof);
            let write_fields = |p: &mut Printer| {
                for id in self.oneof_fields(oneof) {
                    self.field(*id).private_members(p);
                }
            };
            p.emit(
                vec![
                    sub("camel_oneof_name", camel_case(name, true)),
                    sub("oneof_name", name),
                    call("oneof_fields", write_fields),
                ],
                r#"
                union $camel_oneof_name$Union {
                  constexpr $camel_oneof_name$Union() : _constinit_{} {}
                  $pbi$::ConstantInitialized _constinit_;
                  $oneof_fields$;
                } $oneof_name$_;
                "#,
            );
            for id in self.oneof_fields(oneof) {
                self.field(*id).static_members(p);
            }
        }
    }
}
