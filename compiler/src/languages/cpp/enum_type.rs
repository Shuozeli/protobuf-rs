//! Enums.

use std::collections::{BTreeMap, BTreeSet, HashMap};

use crate::analyzer::pool::{self, Element, EnumId};
use crate::generator::{call, sub, Printer, Sub};
use crate::schema::EnumValueOptions;

use crate::languages::cpp::context::{feature, Context};
use crate::languages::cpp::enum_data;
use crate::languages::cpp::field_traits::int32_literal;
use crate::languages::cpp::variable::{self, variable, Variable};

/// Writes the code of one enum.
pub struct EnumGenerator<'c> {
    context: &'c Context<'c>,
    id: EnumId,
    has_reflection: bool,
    returns_view: bool,
    /// Sorted, without duplicates.
    numbers: Vec<i32>,
    variables: Vec<Variable>,
}

fn is_deprecated(value: &pool::EnumValue) -> bool {
    let is_set = |options: &EnumValueOptions| options.deprecated == Some(true);
    value.settings.options.as_ref().is_some_and(is_set)
}

/// Prefix of the names of values and constants outside of a message class.
fn enum_prefix(context: &Context, id: EnumId) -> String {
    match context.pool[id].containing_type {
        Some(_) => format!("{}_", context.enum_name(id)),
        None => String::new(),
    }
}

impl<'c> EnumGenerator<'c> {
    pub fn new(context: &'c Context<'c>, id: EnumId) -> Self {
        let node = &context.pool[id];
        let numbers = node.values.iter().map(|value| context.pool[*value].number);
        let numbers: BTreeSet<i32> = numbers.collect();
        let numbers: Vec<i32> = numbers.into_iter().collect();
        let returns_view = context.enum_feature(id, feature::ENUM_NAME_USES_STRING_VIEW) == 1;

        let class = context.enum_name(id);
        let options = node.settings.options.as_ref();
        let is_deprecated = options.is_some_and(|options| options.deprecated == Some(true));
        let if_deprecated = |text: &'static str| if is_deprecated { text } else { "" };
        let return_type = if returns_view {
            "::absl::string_view"
        } else {
            "const ::std::string&"
        };
        let variables = vec![
            variable("Enum", &node.name),
            variable("Enum_", context.local_enum_name(id)),
            variable("Msg_Enum", class),
            variable("::Msg_Enum", context.qualified_enum_name(id)),
            variable("Msg_Enum_", enum_prefix(context, id)),
            variable("kMin", numbers[0]),
            variable("kMax", numbers[numbers.len() - 1]),
            variable("return_type", return_type),
            variable("nodiscard", "[[nodiscard]]"),
            variable(
                "IGNORE_DEPRECATION_START",
                if_deprecated("PROTOBUF_IGNORE_DEPRECATION_START\n"),
            ),
            variable(
                "IGNORE_DEPRECATION_STOP",
                if_deprecated("PROTOBUF_IGNORE_DEPRECATION_STOP\n"),
            ),
        ];
        Self {
            context,
            id,
            has_reflection: context.has_descriptor_methods(node.file),
            returns_view,
            numbers,
            variables,
        }
    }

    fn node(&self) -> &'c pool::Enum {
        &self.context.pool[self.id]
    }

    fn values(&self) -> impl Iterator<Item = &'c pool::EnumValue> + 'c {
        let pool = self.context.pool;
        self.node().values.iter().map(|value| &pool[*value])
    }

    fn min(&self) -> i32 {
        self.numbers[0]
    }

    fn max(&self) -> i32 {
        self.numbers[self.numbers.len() - 1]
    }

    fn has_array_size(&self) -> bool {
        self.max() != i32::MAX
    }

    /// Whether the runtime keeps the names in an array by number.
    fn is_dense(&self) -> bool {
        let range = i64::from(self.max()) - i64::from(self.min());
        self.has_reflection && (range < 16 || range < 2 * self.node().values.len() as i64)
    }

    fn write_without_warnings(&self, p: &mut Printer, write: impl FnOnce(&mut Printer)) {
        variable::with(p, &self.variables, |p| {
            p.emit(vec![], "$IGNORE_DEPRECATION_START$");
            write(p);
            p.emit(vec![], "$IGNORE_DEPRECATION_STOP$");
        });
    }

    /// A name for the enum itself.
    fn annotated(&self, key: &str, name: String) -> Sub<'static> {
        sub(key, name).annotated_as(self.context.annotation(Element::Enum(self.id), None))
    }

    fn write_values(&self, p: &mut Printer) {
        for value in &self.node().values {
            let node = &self.context.pool[*value];
            let deprecated = if is_deprecated(node) {
                "[[deprecated]]"
            } else {
                ""
            };
            let (prefix, name) = (
                enum_prefix(self.context, self.id),
                self.context.enum_value_name(*value),
            );
            let annotation = self.context.annotation(Element::EnumValue(*value), None);
            p.emit(
                vec![
                    sub("Msg_Enum_VALUE", format!("{prefix}{name}")).annotated_as(annotation),
                    sub("kNumber", int32_literal(node.number)),
                    sub("DEPRECATED", deprecated),
                ],
                r#"
                $Msg_Enum_VALUE$$ DEPRECATED$ = $kNumber$,
                "#,
            );
        }
    }

    /// Values that make the compiler use a type that has room for all numbers.
    fn write_sentinels(&self, p: &mut Printer) {
        if self.node().is_closed() {
            return;
        }
        p.emit(
            vec![],
            r#"
            $Msg_Enum$_$Msg_Enum_$INT_MIN_SENTINEL_DO_NOT_USE_ =
                ::std::numeric_limits<::int32_t>::min(),
            $Msg_Enum$_$Msg_Enum_$INT_MAX_SENTINEL_DO_NOT_USE_ =
                ::std::numeric_limits<::int32_t>::max(),
            "#,
        );
    }

    pub fn write_definition(&self, p: &mut Printer) {
        let (prefix, name) = (enum_prefix(self.context, self.id), &self.node().name);
        let names = vec![
            self.annotated("Msg_Enum_Enum_MIN", format!("{prefix}{name}_MIN")),
            self.annotated("Msg_Enum_Enum_MAX", format!("{prefix}{name}_MAX")),
        ];
        variable::with(p, &self.variables, |p| {
            p.push_variables(names);
            p.emit(
                vec![
                    self.annotated("Msg_Enum_annotated", self.context.enum_name(self.id)),
                    call("values", |p| self.write_values(p)).with_suffix(","),
                    call("open_enum_sentinels", |p| self.write_sentinels(p)).with_suffix(","),
                ],
                r#"
                enum $Msg_Enum_annotated$ : int {
                  $values$,
                  $open_enum_sentinels$,
                };

                $IGNORE_DEPRECATION_START$
                $dllexport_decl $extern const uint32_t $Msg_Enum$_internal_data_[];
                inline constexpr $Msg_Enum$ $Msg_Enum_Enum_MIN$ =
                    static_cast<$Msg_Enum$>($kMin$);
                inline constexpr $Msg_Enum$ $Msg_Enum_Enum_MAX$ =
                    static_cast<$Msg_Enum$>($kMax$);
                "#,
            );
            self.write_is_valid(p);
            if self.has_array_size() {
                p.emit(
                    vec![self.annotated(
                        "Msg_Enum_Enum_ARRAYSIZE",
                        format!("{prefix}{name}_ARRAYSIZE"),
                    )],
                    r#"
                    inline constexpr int $Msg_Enum_Enum_ARRAYSIZE$ = $kMax$ + 1;
                    "#,
                );
            }
            self.write_name_and_parse(p);
            p.emit(vec![], "$IGNORE_DEPRECATION_STOP$");
            p.pop_variables();
        });
    }

    fn write_name_and_parse(&self, p: &mut Printer) {
        if self.has_reflection {
            p.emit(
                vec![],
                r#"
                $nodiscard $$dllexport_decl $const $pb$::EnumDescriptor* $nonnull$
                $Msg_Enum$_descriptor();
                $nodiscard $inline auto ProtobufInternalGetEnumDescriptor($Msg_Enum$) {
                  return $Msg_Enum$_descriptor();
                }
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                $nodiscard $$return_type$ $Msg_Enum$_Name($Msg_Enum$ value);
                "#,
            );
        }
        let write_assert = |p: &mut Printer| {
            p.emit(
                vec![],
                r#"
                static_assert(::std::is_same<T, $Msg_Enum$>::value ||
                                  ::std::is_integral<T>::value,
                              "Incorrect type passed to $Enum$_Name().");
                "#,
            );
        };
        if self.is_dense() || !self.has_reflection {
            p.emit(
                vec![call("static_assert", write_assert)],
                r#"
                template <typename T>
                $nodiscard $$return_type$ $Msg_Enum$_Name(T value) {
                  $static_assert$;
                  return $Msg_Enum$_Name(static_cast<$Msg_Enum$>(value));
                }
                "#,
            );
            if self.is_dense() {
                p.emit(
                    vec![],
                    r#"
                    template <>
                    $nodiscard $inline $return_type$ $Msg_Enum$_Name($Msg_Enum$ value) {
                      return $pbi$::NameOfDenseEnum<$Msg_Enum$_descriptor, $kMin$, $kMax$>(
                          static_cast<int>(value));
                    }
                    "#,
                );
            }
        } else {
            p.emit(
                vec![call("static_assert", write_assert)],
                r#"
                template <typename T>
                $nodiscard $$return_type$ $Msg_Enum$_Name(T value) {
                  $static_assert$;
                  return $pbi$::NameOfEnum($Msg_Enum$_descriptor(), value);
                }
                "#,
            );
        }
        if self.has_reflection {
            p.emit(
                vec![],
                r#"
                $nodiscard $inline bool $Msg_Enum$_Parse(
                    ::absl::string_view name, $Msg_Enum$* $nonnull$ value) {
                  return $pbi$::ParseNamedEnum<$Msg_Enum$>($Msg_Enum$_descriptor(), name,
                                                           value);
                }
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                $nodiscard $bool $Msg_Enum$_Parse(
                    ::absl::string_view name, $Msg_Enum$* $nonnull$ value);
                "#,
            );
        }
    }

    fn write_is_valid(&self, p: &mut Printer) {
        let has_no_gaps =
            i64::from(self.min()) + self.numbers.len() as i64 - 1 == i64::from(self.max());
        if has_no_gaps {
            p.emit(
                vec![],
                r#"
                $nodiscard $inline bool $Msg_Enum$_IsValid(int value) {
                  return $kMin$ <= value && value <= $kMax$;
                }
                "#,
            );
        } else if self.min() >= 0 && self.max() < 64 {
            let bits = self.numbers.iter().map(|number| 1u64 << number);
            p.emit(
                vec![sub("bitmap", bits.sum::<u64>())],
                r#"
                $nodiscard $inline bool $Msg_Enum$_IsValid(int value) {
                  return 0 <= value && value <= $kMax$ && (($bitmap$u >> value) & 1) != 0;
                }
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                $nodiscard $inline bool $Msg_Enum$_IsValid(int value) {
                  return $pbi$::ValidateEnum(value, $Msg_Enum$_internal_data_);
                }
                "#,
            );
        }
    }

    /// Code in the namespace of the runtime.
    pub fn write_specializations(&self, p: &mut Printer) {
        self.write_without_warnings(p, |p| {
            p.emit(
                vec![],
                r#"
                template <>
                struct is_proto_enum<$::Msg_Enum$> : std::true_type {};
                "#,
            );
            if self.has_reflection {
                p.emit(
                    vec![],
                    r#"
                    template <>
                    inline const EnumDescriptor* $nonnull$ GetEnumDescriptor<$::Msg_Enum$>() {
                      return $::Msg_Enum$_descriptor();
                    }
                    "#,
                );
            } else {
                p.emit(
                    vec![],
                    r#"
                    template <>
                    struct internal::LiteEnumFuncs<$::Msg_Enum$> {
                      static constexpr bool kIsDefined = true;
                      static constexpr auto kParseFunc = $::Msg_Enum$_Parse;
                      static constexpr auto kNameFunc = $::Msg_Enum$_Name<int>;
                    };
                    "#,
                );
            }
        });
    }

    /// Short names inside the class of the message that has the enum.
    pub fn write_symbol_imports(&self, p: &mut Printer) {
        let name = &self.node().name;
        self.write_without_warnings(p, |p| {
            p.emit(
                vec![self.annotated("Enum_", self.context.local_enum_name(self.id))],
                r#"
                using $Enum_$ = $Msg_Enum$;
                "#,
            );
            for value in &self.node().values {
                let node = &self.context.pool[*value];
                let (keyword, start, stop) = if is_deprecated(node) {
                    (
                        "[[deprecated]]",
                        "PROTOBUF_IGNORE_DEPRECATION_START",
                        "PROTOBUF_IGNORE_DEPRECATION_STOP",
                    )
                } else {
                    ("", "", "")
                };
                let annotation = self.context.annotation(Element::EnumValue(*value), None);
                p.emit(
                    vec![
                        sub("VALUE", self.context.enum_value_name(*value)).annotated_as(annotation),
                        sub("DEPRECATED", keyword),
                        sub("IGNORE_DEPRECATION_START", start),
                        sub("IGNORE_DEPRECATION_STOP", stop),
                    ],
                    r#"
                    $IGNORE_DEPRECATION_START$
                    $DEPRECATED $static constexpr $Enum_$ $VALUE$ = $Msg_Enum$_$VALUE$;
                    $IGNORE_DEPRECATION_STOP$
                    "#,
                );
            }
            p.emit(
                vec![
                    self.annotated("Enum_MIN", format!("{name}_MIN")),
                    self.annotated("Enum_MAX", format!("{name}_MAX")),
                ],
                r#"
                $nodiscard $static inline bool $Enum$_IsValid(int value) {
                  return $Msg_Enum$_IsValid(value);
                }
                static constexpr $Enum_$ $Enum_MIN$ = $Msg_Enum$_$Enum$_MIN;
                static constexpr $Enum_$ $Enum_MAX$ = $Msg_Enum$_$Enum$_MAX;
                "#,
            );
            if self.has_array_size() {
                p.emit(
                    vec![self.annotated("Enum_ARRAYSIZE", format!("{name}_ARRAYSIZE"))],
                    r#"
                    static constexpr int $Enum_ARRAYSIZE$ = $Msg_Enum$_$Enum$_ARRAYSIZE;
                    "#,
                );
            }
            if self.has_reflection {
                p.emit(
                    vec![],
                    r#"
                    static inline const $pb$::EnumDescriptor* $nonnull$ $Enum$_descriptor() {
                      return $Msg_Enum$_descriptor();
                    }
                    "#,
                );
            }
            p.emit(
                vec![],
                r#"
                template <typename T>
                $nodiscard $static inline $return_type$ $Enum$_Name(T value) {
                  return $Msg_Enum$_Name(value);
                }
                $nodiscard $static inline bool $Enum$_Parse(
                    ::absl::string_view name, $Enum_$* $nonnull$ value) {
                  return $Msg_Enum$_Parse(name, value);
                }
                "#,
            );
        });
    }

    /// Definitions for the source file. The index is the one among all enums
    /// of the file.
    pub fn write_methods(&self, index: usize, p: &mut Printer) {
        self.write_without_warnings(p, |p| {
            if self.has_reflection {
                p.emit(
                    vec![sub("idx", index)],
                    r#"
                    $nodiscard $const $pb$::EnumDescriptor* $nonnull$
                    $Msg_Enum$_descriptor() {
                      $pbi$::AssignDescriptors(&$desc_table$);
                      return $file_level_enum_descriptors$[$idx$];
                    }
                    "#,
                );
            }
            let write_data = |p: &mut Printer| {
                for word in enum_data::encode(&self.numbers) {
                    p.emit(vec![sub("n", word)], "$n$u, ");
                }
            };
            p.emit(
                vec![call("encoded", write_data)],
                r#"
                PROTOBUF_CONSTINIT const uint32_t $Msg_Enum$_internal_data_[] = {
                    $encoded$};
                "#,
            );
            if !self.has_reflection {
                self.write_name_tables(p);
            }
        });
    }

    /// Tables to find names and numbers without a descriptor. All names are
    /// in one literal, in alphabetical order.
    fn write_name_tables(&self, p: &mut Printer) {
        let by_name: BTreeMap<&str, i32> = self
            .values()
            .map(|value| (value.name.as_str(), value.number))
            .collect();
        // The first of several names is the main one.
        let mut main_names: HashMap<i32, &str> = HashMap::new();
        for value in self.values() {
            main_names.entry(value.number).or_insert(&value.name);
        }
        let mut by_number: BTreeMap<i32, usize> = BTreeMap::new();
        for (index, number) in by_name.values().enumerate() {
            by_number.entry(*number).or_insert(index);
        }
        let write_names = |p: &mut Printer| {
            for name in by_name.keys() {
                p.emit(
                    vec![sub("name", name)],
                    r#"
                    "$name$"
                    "#,
                );
            }
        };
        let write_entries = |p: &mut Printer| {
            let mut offset = 0;
            for (name, number) in &by_name {
                p.emit(
                    vec![
                        sub("number", number),
                        sub("offset", offset),
                        sub("len", name.len()),
                    ],
                    r#"
                    {{&$Msg_Enum$_names[$offset$], $len$}, $number$},
                    "#,
                );
                offset += name.len();
            }
        };
        let write_order = |p: &mut Printer| {
            for (number, index) in &by_number {
                p.emit(
                    vec![
                        sub("number", number),
                        sub("index", index),
                        sub("name", main_names[number]),
                    ],
                    r#"
                    $index$,  // $number$ -> $name$
                    "#,
                );
            }
        };
        p.emit(
            vec![
                sub("num_declared", self.node().values.len()),
                call("names", write_names),
                call("entries", write_entries),
                call("entries_by_number", write_order),
            ],
            r#"
            static const char $Msg_Enum$_names[] = {
                $names$,
            };

            static const $pbi$::EnumEntry $Msg_Enum$_entries[] = {
                $entries$,
            };

            static const int $Msg_Enum$_entries_by_number[] = {
                $entries_by_number$,
            };

            $nodiscard $bool $Msg_Enum$_Parse(::absl::string_view name,
                                              $Msg_Enum$* $nonnull$ value) {
              int int_value;
              bool success = $pbi$::LookUpEnumValue(
                  $Msg_Enum$_entries, $num_declared$, name, &int_value);
              if (success) {
                *value = static_cast<$Msg_Enum$>(int_value);
              }
              return success;
            }
            "#,
        );
        let count = sub("num_unique", by_number.len());
        if self.returns_view {
            p.emit(
                vec![count],
                r#"
                $nodiscard $::absl::string_view $Msg_Enum$_Name($Msg_Enum$ value) {
                  int idx = $pbi$::LookUpEnumName($Msg_Enum$_entries,
                                                  $Msg_Enum$_entries_by_number,
                                                  $num_unique$, value);
                  return idx == -1
                             ? ""
                             : $Msg_Enum$_entries[$Msg_Enum$_entries_by_number[idx]]
                                   .name;
                }
                "#,
            );
        } else {
            p.emit(
                vec![count],
                r#"
                static $pbi$::ExplicitlyConstructed<::std::string>
                    $Msg_Enum$_strings[$num_unique$] = {};

                $nodiscard $const ::std::string& $Msg_Enum$_Name($Msg_Enum$ value) {
                  static const bool kDummy = $pbi$::InitializeEnumStrings(
                      $Msg_Enum$_entries, $Msg_Enum$_entries_by_number, $num_unique$,
                      $Msg_Enum$_strings);
                  (void)kDummy;

                  int idx = $pbi$::LookUpEnumName($Msg_Enum$_entries,
                                                  $Msg_Enum$_entries_by_number,
                                                  $num_unique$, value);
                  return idx == -1 ? $pbi$::GetEmptyString() : $Msg_Enum$_strings[idx].get();
                }
                "#,
            );
        }
    }
}
