//! Enums.

use crate::analyzer::pool::{DescriptorPool, EnumId, EnumValueId};
use crate::generator::{call, sub, Printer};
use crate::languages::rust::context::Context;
use crate::languages::rust::mini_descriptor::encode_enum;
use crate::languages::rust::names::{enum_name, EnumValueNames};
use std::collections::{HashMap, HashSet};

/// The first value with a number.
struct Value {
    name: String,
    id: EnumValueId,
    number: i32,
    /// Other names for the same number.
    aliases: Vec<(String, EnumValueId)>,
}

/// The values of an enum. Those with the same name in Rust as an earlier one
/// are left out.
fn values(pool: &DescriptorPool, id: EnumId) -> Vec<Value> {
    let names = EnumValueNames::new(&pool[id].name);
    let mut seen = HashSet::new();
    let mut positions = HashMap::new();
    let mut values: Vec<Value> = Vec::new();
    for id in &pool[id].values {
        let number = pool[*id].number;
        let name = names.get(&pool[*id].name);
        if !seen.insert(name.clone()) {
            continue;
        }
        let position = *positions.entry(number).or_insert(values.len());
        match values.get_mut(position) {
            Some(value) => value.aliases.push((name, *id)),
            None => values.push(Value {
                name,
                id: *id,
                number,
                aliases: Vec::new(),
            }),
        }
    }
    values
}

pub fn generate(ctx: Context, p: &mut Printer, id: EnumId) {
    let node = &ctx.pool[id];
    let name = enum_name(ctx.pool, id);
    let values = values(ctx.pool, id);
    let default = node.values.first().map_or(0, |id| ctx.pool[*id].number);
    let numbers: Vec<String> = values.iter().map(|v| v.number.to_string()).collect();
    p.emit(
        vec![
            sub("name", &name),
            sub("definition_name", ctx.annotated(&name, &node.path)),
            call("variants", |p| generate_constants(ctx, p, &values)),
            call("constant_name_fn", |p| generate_constant_name(p, &values)),
            sub("default_int_value", default),
            sub("known_values_pattern", numbers.join("|")),
            call("impl_from_i32", |p| {
                if node.is_closed() {
                    p.emit(
                        vec![],
                        r"
                            impl $std$::convert::TryFrom<i32> for $name$ {
                              type Error = $pb$::UnknownEnumValue<Self>;

                              fn try_from(val: i32) -> $Result$<$name$, Self::Error> {
                                if <Self as $pbi$::Enum>::is_known(val) {
                                  Ok(Self(val))
                                } else {
                                  Err($pb$::UnknownEnumValue::new($pbi$::Private, val))
                                }
                              }
                            }
                        ",
                    );
                } else {
                    p.emit(
                        vec![],
                        r"
                            impl $std$::convert::From<i32> for $name$ {
                              fn from(val: i32) -> $name$ {
                                Self(val)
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
                            impl $pbr$::CppMapTypeConversions for $name$ {
                                fn get_prototype() -> $pbr$::FfiMapValue {
                                    Self::to_map_value(Self::default())
                                }

                                fn to_map_value(self) -> $pbr$::FfiMapValue {
                                    $pbr$::FfiMapValue::make_u32(self.0 as u32)
                                }

                                unsafe fn from_map_value<'a>(value: $pbr$::FfiMapValue) -> $pb$::View<'a, Self> {
                                    debug_assert_eq!(value.tag, $pbr$::FfiMapValueTag::U32);
                                    $name$(unsafe { value.val.u as i32 })
                                }
                            }
                        ",
                    );
                }
                p.emit(
                    vec![],
                    r"
                        impl $pbi$::EntityType for $name$ {
                            type Tag = $pbi$::entity_tag::EnumTag;
                        }
                    ",
                );
            }),
            call("mini_table", |p| {
                if ctx.is_upb() && node.is_closed() {
                    p.emit(
                        vec![sub("mini_descriptor", encode_enum(ctx.pool, id))],
                        r#"
                            unsafe impl $pbr$::AssociatedMiniTableEnum for $name$ {
                              fn mini_table() -> $pbr$::MiniTableEnumPtr {
                                static MINI_TABLE: $std$::sync::OnceLock<$pbr$::MiniTableEnumInitPtr> =
                                    $std$::sync::OnceLock::new();
                                MINI_TABLE.get_or_init(|| unsafe {
                                  $pbr$::MiniTableEnumInitPtr(
                                      $pbr$::build_enum_mini_table("$mini_descriptor$"))
                                }).0
                              }
                            }
                        "#,
                    );
                }
            }),
        ],
        r#"
            #[repr(transparent)]
            #[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
            pub struct $definition_name$(i32);

            #[allow(non_upper_case_globals)]
            impl $name$ {
              $variants$

              $constant_name_fn$

              /// Returns the numeric value of this enum value, as declared in the
              /// .proto file.
              ///
              /// Unlike the `Into<i32>` impl, this is a `const fn`, so it can be
              /// used to initialize constants and statics.
              pub const fn number(self) -> i32 {
                self.0
              }
            }

            impl $std$::convert::From<$name$> for i32 {
              fn from(val: $name$) -> i32 {
                val.0
              }
            }

            $impl_from_i32$

            impl $std$::default::Default for $name$ {
              fn default() -> Self {
                Self($default_int_value$)
              }
            }

            impl $std$::fmt::Debug for $name$ {
              fn fmt(&self, f: &mut $std$::fmt::Formatter<'_>) -> $std$::fmt::Result {
                if let Some(constant_name) = self.constant_name() {
                  write!(f, "$name$::{}", constant_name)
                } else {
                  write!(f, "$name$::from({})", self.0)
                }
              }
            }

            impl $pb$::IntoProxied<i32> for $name$ {
              fn into_proxied(self, _: $pbi$::Private) -> i32 {
                self.0
              }
            }

            impl $pbi$::SealedInternal for $name$ {}

            impl $pb$::Proxied for $name$ {
              type View<'a> = $name$;
            }

            impl $pb$::AsView for $name$ {
              type Proxied = $name$;

              fn as_view(&self) -> $name$ {
                *self
              }
            }

            impl<'msg> $pb$::IntoView<'msg> for $name$ {
              fn into_view<'shorter>(self) -> $name$ where 'msg: 'shorter {
                self
              }
            }

            // SAFETY: this is an enum type
            unsafe impl $pbi$::Enum for $name$ {
              const NAME: &'static str = "$name$";

              fn is_known(value: i32) -> bool {
                matches!(value, $known_values_pattern$)
              }
            }

            $type_conversions_impl$

            $mini_table$
        "#,
    );
    if ctx.is_cpp() {
        p.emit(
            vec![sub("name", &name)],
            r"
                unsafe impl $pb$::Singular for $name$ {
                  fn repeated_new(_private: $pbi$::Private) -> $pb$::Repeated<Self> {
                    $pbr$::new_enum_repeated()
                  }

                  unsafe fn repeated_free(_private: $pbi$::Private, f: &mut $pb$::Repeated<Self>) {
                    unsafe { $pbr$::free_enum_repeated(f) }
                  }

                  fn repeated_len(_private: $pbi$::Private, r: $pb$::View<$pb$::Repeated<Self>>) -> usize {
                    $pbr$::cast_enum_repeated_view(r).len()
                  }

                  fn repeated_push(_private: $pbi$::Private, r: $pb$::Mut<$pb$::Repeated<Self>>, val: impl $pb$::IntoProxied<$name$>) {
                    $pbr$::cast_enum_repeated_mut(r).push(val.into_proxied($pbi$::Private))
                  }

                  fn repeated_clear(_private: $pbi$::Private, r: $pb$::Mut<$pb$::Repeated<Self>>) {
                    $pbr$::cast_enum_repeated_mut(r).clear()
                  }

                  unsafe fn repeated_get_unchecked(
                      _private: $pbi$::Private,
                      r: $pb$::View<$pb$::Repeated<Self>>,
                      index: usize,
                  ) -> $pb$::View<$name$> {
                    // SAFETY: In-bounds as promised by the caller.
                    unsafe {
                      $pbr$::cast_enum_repeated_view(r)
                        .get_unchecked(index)
                        .try_into()
                        .unwrap_unchecked()
                    }
                  }

                  unsafe fn repeated_set_unchecked(
                      _private: $pbi$::Private,
                      r: $pb$::Mut<$pb$::Repeated<Self>>,
                      index: usize,
                      val: impl $pb$::IntoProxied<$name$>,
                  ) {
                    // SAFETY: In-bounds as promised by the caller.
                    unsafe {
                      $pbr$::cast_enum_repeated_mut(r)
                        .set_unchecked(index, val.into_proxied($pbi$::Private))
                    }
                  }

                  fn repeated_copy_from(
                      _private: $pbi$::Private,
                      src: $pb$::View<$pb$::Repeated<Self>>,
                      dest: $pb$::Mut<$pb$::Repeated<Self>>,
                  ) {
                    $pbr$::cast_enum_repeated_mut(dest)
                      .copy_from($pbr$::cast_enum_repeated_view(src))
                  }

                  fn repeated_reserve(
                      _private: $pbi$::Private,
                      r: $pb$::Mut<$pb$::Repeated<Self>>,
                      additional: usize,
                  ) {
                      // SAFETY:
                      // - `f.as_raw()` is valid.
                      $pbr$::reserve_enum_repeated_mut(r, additional);
                  }
                }
            ",
        );
    }
}

fn generate_constants(ctx: Context, p: &mut Printer, values: &[Value]) {
    for value in values {
        let mut constant = |name: &str, id: EnumValueId| {
            p.emit(
                vec![
                    sub("variant_name", ctx.annotated(name, &ctx.pool[id].path)),
                    sub("number", value.number),
                ],
                r"
                    pub const $variant_name$: $name$ = $name$($number$);
                ",
            );
        };
        constant(&value.name, value.id);
        for (alias, id) in &value.aliases {
            constant(alias, *id);
        }
    }
}

fn generate_constant_name(p: &mut Printer, values: &[Value]) {
    let cases = |p: &mut Printer| {
        for value in values {
            p.emit(
                vec![
                    sub("number", value.number),
                    sub("variant_name", &value.name),
                ],
                r#"
                    $number$ => "$variant_name$",
                "#,
            );
        }
    };
    p.emit(
        vec![call("name_cases", cases)],
        r"
            fn constant_name(&self) -> $Option$<&'static str> {
              #[allow(unreachable_patterns)] // In the case of aliases, just emit them all and let the first one match.
              Some(match self.0 {
                $name_cases$
                _ => return None
              })
            }
        ",
    );
}
