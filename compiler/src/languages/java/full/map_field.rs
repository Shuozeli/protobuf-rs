//! Map fields.

use super::field::FieldTemplates;
use crate::generator::Printer;
use crate::languages::java::field_info::FieldInfo;
use crate::languages::java::java_type::JavaType;
use crate::languages::java::template::Template;

/// A map field.
pub struct Map;

impl Map {
    fn interface_get_count_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write("$deprecation$int get$capitalized_name$Count();\n");
    }

    fn interface_contains_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$boolean contains$capitalized_name$(
                $key_type$ key);
        ",
        );
    }

    fn interface_get_map_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.map_value_type() == JavaType::Enum {
            p.write(
                r"
                /**
                 * Use {@link #get$capitalized_name$Map()} instead.
                 */
                @java.lang.Deprecated
                java.util.Map<$boxed_key_type$, $value_enum_type$>
                get$capitalized_name$();
            ",
            );
            f.doc(p);
            p.write(
                r"
                $deprecation$java.util.Map<$boxed_key_type$, $value_enum_type$>
                get$capitalized_name$Map();
            ",
            );
        } else {
            p.write(
                r"
                /**
                 * Use {@link #get$capitalized_name$Map()} instead.
                 */
                @java.lang.Deprecated
                java.util.Map<$type_parameters$>
                get$capitalized_name$();
            ",
            );
            f.doc(p);
            p.write(
                r"
                $deprecation$java.util.Map<$type_parameters$>
                get$capitalized_name$Map();
            ",
            );
        }
    }

    fn interface_get_or_default_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.map_value_type() == JavaType::Enum {
            f.doc(p);
            p.write(
                r"
                $deprecation$$value_enum_type_pass_through_nullness$ get$capitalized_name$OrDefault(
                    $key_type$ key,
                    $value_enum_type_pass_through_nullness$         defaultValue);
            ",
            );
        } else {
            f.doc(p);
            p.write(
                r"
                $deprecation$$value_type_pass_through_nullness$ get$capitalized_name$OrDefault(
                    $key_type$ key,
                    $value_type_pass_through_nullness$ defaultValue);
            ",
            );
        }
    }

    fn interface_get_or_throw_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.map_value_type() == JavaType::Enum {
            f.doc(p);
            p.write(
                r"
                $deprecation$$value_enum_type$ get$capitalized_name$OrThrow(
                    $key_type$ key);
            ",
            );
        } else {
            f.doc(p);
            p.write(
                r"
                $deprecation$$value_type$ get$capitalized_name$OrThrow(
                    $key_type$ key);
            ",
            );
        }
    }

    fn interface_get_value_map_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.map_value_type() == JavaType::Enum && f.map_has_unknown_enum_values() {
            p.write(
                r"
                /**
                 * Use {@link #get$capitalized_name$ValueMap()} instead.
                 */
                @java.lang.Deprecated
                java.util.Map<$type_parameters$>
                get$capitalized_name$Value();
            ",
            );
            f.doc(p);
            p.write(
                r"
                $deprecation$java.util.Map<$type_parameters$>
                get$capitalized_name$ValueMap();
            ",
            );
        }
    }

    fn interface_get_value_or_default_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.map_value_type() == JavaType::Enum && f.map_has_unknown_enum_values() {
            f.doc(p);
            p.write(
                r"
                $deprecation$$value_type_pass_through_nullness$ get$capitalized_name$ValueOrDefault(
                    $key_type$ key,
                    $value_type_pass_through_nullness$ defaultValue);
            ",
            );
        }
    }

    fn interface_get_value_or_throw_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.map_value_type() == JavaType::Enum && f.map_has_unknown_enum_values() {
            f.doc(p);
            p.write(
                r"
                $deprecation$$value_type$ get$capitalized_name$ValueOrThrow(
                    $key_type$ key);
            ",
            );
        }
    }

    fn builder_clear_method(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            $deprecation$public Builder clear$capitalized_name$() {
              $clear_has_field_bit$
              internalGetMutable$capitalized_name$().getMutableMap()
                  .clear();
              return this;
            }
        ",
        );
    }

    fn builder_remove_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder remove$capitalized_name$(
                $key_type$ key) {
              $key_null_check$
              internalGetMutable$capitalized_name$().getMutableMap()
                  .remove(key);
              return this;
            }
        ",
        );
    }

    fn builder_put_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.map_value_type() == JavaType::Enum {
            p.write(
                r"
                /**
                 * Use alternate mutation accessors instead.
                 */
                @java.lang.Deprecated
                public java.util.Map<$boxed_key_type$, $value_enum_type$>
                    getMutable$capitalized_name$() {
                  $set_has_field_bit$
                  return internalGetAdapted$capitalized_name$Map(
                       internalGetMutable$capitalized_name$().getMutableMap());
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                $deprecation$public Builder put$capitalized_name$(
                    $key_type$ key,
                    $value_enum_type$ value) {
                  $key_null_check$
                  $value_null_check$
                  internalGetMutable$capitalized_name$().getMutableMap()
                      .put(key, $name$ValueConverter.doBackward(value));
                  $set_has_field_bit$
                  return this;
                }
            ",
            );
        } else {
            p.write(
                r"
                /**
                 * Use alternate mutation accessors instead.
                 */
                @java.lang.Deprecated
                public java.util.Map<$type_parameters$>
                    getMutable$capitalized_name$() {
                  $set_has_field_bit$
                  return internalGetMutable$capitalized_name$().getMutableMap();
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                $deprecation$public Builder put$capitalized_name$(
                    $key_type$ key,
                    $value_type$ value) {
                  $key_null_check$
                  $value_null_check$
                  internalGetMutable$capitalized_name$().getMutableMap()
                      .put(key, value);
                  $set_has_field_bit$
                  return this;
                }
            ",
            );
        }
    }

    fn builder_put_all_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.map_value_type() == JavaType::Enum {
            f.doc(p);
            p.write(
                r"
                $deprecation$public Builder putAll$capitalized_name$(
                    java.util.Map<$boxed_key_type$, $value_enum_type$> values) {
                  internalGetAdapted$capitalized_name$Map(
                      internalGetMutable$capitalized_name$().getMutableMap())
                          .putAll(values);
                  $set_has_field_bit$
                  return this;
                }
            ",
            );
        } else {
            f.doc(p);
            p.write(
                r"
                $deprecation$public Builder putAll$capitalized_name$(
                    java.util.Map<$type_parameters$> values) {
                  internalGetMutable$capitalized_name$().getMutableMap()
                      .putAll(values);
                  $set_has_field_bit$
                  return this;
                }
            ",
            );
        }
    }

    fn builder_put_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.map_value_type() == JavaType::Enum && f.map_has_unknown_enum_values() {
            p.write(
                r"
                /**
                 * Use alternate mutation accessors instead.
                 */
                @java.lang.Deprecated
                public java.util.Map<$boxed_key_type$, $boxed_value_type$>
                getMutable$capitalized_name$Value() {
                  $set_has_field_bit$
                  return internalGetMutable$capitalized_name$().getMutableMap();
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                $deprecation$public Builder put$capitalized_name$Value(
                    $key_type$ key,
                    $value_type$ value) {
                  $key_null_check$
                  $value_null_check$
                  internalGetMutable$capitalized_name$().getMutableMap()
                      .put(key, value);
                  $set_has_field_bit$
                  return this;
                }
            ",
            );
        }
    }

    fn builder_put_all_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.map_value_type() == JavaType::Enum && f.map_has_unknown_enum_values() {
            f.doc(p);
            p.write(
                r"
                $deprecation$public Builder putAll$capitalized_name$Value(
                    java.util.Map<$boxed_key_type$, $boxed_value_type$> values) {
                  internalGetMutable$capitalized_name$().getMutableMap()
                      .putAll(values);
                  $set_has_field_bit$
                  return this;
                }
            ",
            );
        }
    }

    fn map_getters(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            $deprecation$public int get$capitalized_name$Count() {
              if ($name$_ == null) { return 0; }
              return $name$_.getMap().size();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public boolean contains$capitalized_name$(
                $key_type$ key) {
              $key_null_check$
              return internalGet$capitalized_name$().getMap().containsKey(key);
            }
        ",
        );
        if f.map_value_type() == JavaType::Enum {
            p.write(
                r"
                /**
                 * Use {@link #get$capitalized_name$Map()} instead.
                 */
                @java.lang.Override
                @java.lang.Deprecated
                public java.util.Map<$boxed_key_type$, $value_enum_type$>
                get$capitalized_name$() {
                  return get$capitalized_name$Map();
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public java.util.Map<$boxed_key_type$, $value_enum_type$>
                get$capitalized_name$Map() {
                  return internalGetAdapted$capitalized_name$Map(
                      internalGet$capitalized_name$().getMap());}
            ",
            );
            f.doc(p);
            p.write(r"
                @java.lang.Override
                $deprecation$public $value_enum_type_pass_through_nullness$ get$capitalized_name$OrDefault(
                    $key_type$ key,
                    $value_enum_type_pass_through_nullness$ defaultValue) {
                  $key_null_check$
                  java.util.Map<$boxed_key_type$, $boxed_value_type$> map =
                      internalGet$capitalized_name$().getMap();
                  return map.containsKey(key)
                         ? $name$ValueConverter.doForward(map.get(key))
                         : defaultValue;
                }
            ");
            f.doc(p);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public $value_enum_type$ get$capitalized_name$OrThrow(
                    $key_type$ key) {
                  $key_null_check$
                  java.util.Map<$boxed_key_type$, $boxed_value_type$> map =
                      internalGet$capitalized_name$().getMap();
                  if (!map.containsKey(key)) {
                    throw new java.lang.IllegalArgumentException();
                  }
                  return $name$ValueConverter.doForward(map.get(key));
                }
            ",
            );
            if f.map_has_unknown_enum_values() {
                p.write(
                    r"
                    /**
                     * Use {@link #get$capitalized_name$ValueMap()} instead.
                     */
                    @java.lang.Override
                    @java.lang.Deprecated
                    public java.util.Map<$boxed_key_type$, $boxed_value_type$>
                    get$capitalized_name$Value() {
                      return get$capitalized_name$ValueMap();
                    }
                ",
                );
                f.doc(p);
                p.write(
                    r"
                    @java.lang.Override
                    $deprecation$public java.util.Map<$boxed_key_type$, $boxed_value_type$>
                    get$capitalized_name$ValueMap() {
                      return internalGet$capitalized_name$().getMap();
                    }
                ",
                );
                f.doc(p);
                p.write(r"
                    @java.lang.Override
                    $deprecation$public $value_type_pass_through_nullness$ get$capitalized_name$ValueOrDefault(
                        $key_type$ key,
                        $value_type_pass_through_nullness$ defaultValue) {
                      $key_null_check$
                      java.util.Map<$boxed_key_type$, $boxed_value_type$> map =
                          internalGet$capitalized_name$().getMap();
                      return map.containsKey(key) ? map.get(key) : defaultValue;
                    }
                ");
                f.doc(p);
                p.write(
                    r"
                    @java.lang.Override
                    $deprecation$public $value_type$ get$capitalized_name$ValueOrThrow(
                        $key_type$ key) {
                      $key_null_check$
                      java.util.Map<$boxed_key_type$, $boxed_value_type$> map =
                          internalGet$capitalized_name$().getMap();
                      if (!map.containsKey(key)) {
                        throw new java.lang.IllegalArgumentException();
                      }
                      return map.get(key);
                    }
                ",
                );
            }
        } else {
            p.write(
                r"
                /**
                 * Use {@link #get$capitalized_name$Map()} instead.
                 */
                @java.lang.Override
                @java.lang.Deprecated
                public java.util.Map<$type_parameters$> get$capitalized_name$() {
                  return get$capitalized_name$Map();
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public java.util.Map<$type_parameters$> get$capitalized_name$Map() {
                  return internalGet$capitalized_name$().getMap();
                }
            ",
            );
            f.doc(p);
            p.write(r"
                @java.lang.Override
                $deprecation$public $value_type_pass_through_nullness$ get$capitalized_name$OrDefault(
                    $key_type$ key,
                    $value_type_pass_through_nullness$ defaultValue) {
                  $key_null_check$
                  java.util.Map<$type_parameters$> map =
                      internalGet$capitalized_name$().getMap();
                  return map.containsKey(key) ? map.get(key) : defaultValue;
                }
            ");
            f.doc(p);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public $value_type$ get$capitalized_name$OrThrow(
                    $key_type$ key) {
                  $key_null_check$
                  java.util.Map<$type_parameters$> map =
                      internalGet$capitalized_name$().getMap();
                  if (!map.containsKey(key)) {
                    throw new java.lang.IllegalArgumentException();
                  }
                  return map.get(key);
                }
            ",
            );
        }
    }

    fn message_map_builder_clear_method(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            $deprecation$public Builder clear$capitalized_name$() {
              $clear_has_field_bit$
              internalGetMutable$capitalized_name$().clear();
              return this;
            }
        ",
        );
    }

    fn message_map_builder_remove_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder remove$capitalized_name$(
                $key_type$ key) {
              $key_null_check$
              internalGetMutable$capitalized_name$().ensureBuilderMap()
                  .remove(key);
              return this;
            }
        ",
        );
    }

    fn message_map_builder_put_method(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            /**
             * Use alternate mutation accessors instead.
             */
            @java.lang.Deprecated
            public java.util.Map<$type_parameters$>
                getMutable$capitalized_name$() {
              $set_has_field_bit$
              return internalGetMutable$capitalized_name$().ensureMessageMap();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder put$capitalized_name$(
                $key_type$ key,
                $value_type$ value) {
              $key_null_check$
              $value_null_check$
              internalGetMutable$capitalized_name$().ensureBuilderMap()
                  .put(key, value);
              $set_has_field_bit$
              return this;
            }
        ",
        );
    }

    fn message_map_builder_put_all_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder putAll$capitalized_name$(
                java.util.Map<$type_parameters$> values) {
              for (java.util.Map.Entry<$type_parameters$> e : values.entrySet()) {
                java.util.Objects.requireNonNull(e.getKey());
                java.util.Objects.requireNonNull(e.getValue());
              }
              internalGetMutable$capitalized_name$().ensureBuilderMap()
                  .putAll(values);
              $set_has_field_bit$
              return this;
            }
        ",
        );
    }

    fn message_map_builder_put_builder_if_absent_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(r"
            $deprecation$public $value_builder_type$ put$capitalized_name$BuilderIfAbsent(
                $key_type$ key) {
              java.util.Map<$boxed_key_type$, $value_interface_type$> builderMap = internalGetMutable$capitalized_name$().ensureBuilderMap();
              $value_interface_type$ entry = builderMap.get(key);
              if (entry == null) {
                entry = $value_type$.newBuilder();
                builderMap.put(key, entry);
              }
              if (entry instanceof $value_type$) {
                entry = (($value_type$) entry).toBuilder();
                builderMap.put(key, entry);
              }
              return ($value_builder_type$) entry;
            }
        ");
    }

    fn message_map_builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(r"
            private static final class $capitalized_name$Converter implements com.google.protobuf.MapFieldBuilder.Converter<$boxed_key_type$, $value_interface_type$, $boxed_value_type$> {
              @java.lang.Override
              public $boxed_value_type$ build($value_interface_type$ val) {
                if (val instanceof $boxed_value_type$) { return ($boxed_value_type$) val; }
                return (($value_builder_type$) val).build();
              }

              @java.lang.Override
              public com.google.protobuf.MapEntry<$boxed_key_type$, $boxed_value_type$> defaultEntry() {
                return $capitalized_name$DefaultEntryHolder.defaultEntry;
              }
            };
            private static final $capitalized_name$Converter $name$Converter = new $capitalized_name$Converter();

            private com.google.protobuf.MapFieldBuilder<
                $builder_type_parameters$> $name$_;
            $deprecation$private com.google.protobuf.MapFieldBuilder<$builder_type_parameters$>
                internalGet$capitalized_name$() {
              if ($name$_ == null) {
                return new com.google.protobuf.MapFieldBuilder<>($name$Converter);
              }
              return $name$_;
            }
            $deprecation$private com.google.protobuf.MapFieldBuilder<$builder_type_parameters$>
                internalGetMutable$capitalized_name$() {
              if ($name$_ == null) {
                $name$_ = new com.google.protobuf.MapFieldBuilder<>($name$Converter);
              }
              $set_has_field_bit$
              $on_changed$
              return $name$_;
            }
        ");
        self.message_map_getters(f, p);
        self.message_map_builder_clear_method(f, p);
        self.message_map_builder_remove_method(f, p);
        self.message_map_builder_put_method(f, p);
        self.message_map_builder_put_all_method(f, p);
        self.message_map_builder_put_builder_if_absent_method(f, p);
    }

    fn message_map_getters(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            $deprecation$public int get$capitalized_name$Count() {
              if ($name$_ == null) { return 0; }
              return $name$_.ensureBuilderMap().size();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public boolean contains$capitalized_name$(
                $key_type$ key) {
              $key_null_check$
              return internalGet$capitalized_name$().ensureBuilderMap().containsKey(key);
            }
            /**
             * Use {@link #get$capitalized_name$Map()} instead.
             */
            @java.lang.Override
            @java.lang.Deprecated
            public java.util.Map<$type_parameters$> get$capitalized_name$() {
              return get$capitalized_name$Map();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.util.Map<$type_parameters$> get$capitalized_name$Map() {
              return internalGet$capitalized_name$().getImmutableMap();
            }
        ",
        );
        f.doc(p);
        p.write(r"
            @java.lang.Override
            $deprecation$public $value_type_pass_through_nullness$ get$capitalized_name$OrDefault(
                $key_type$ key,
                $value_type_pass_through_nullness$ defaultValue) {
              $key_null_check$
              java.util.Map<$boxed_key_type$, $value_interface_type$> map = internalGetMutable$capitalized_name$().ensureBuilderMap();
              return map.containsKey(key) ? $name$Converter.build(map.get(key)) : defaultValue;
            }
        ");
        f.doc(p);
        p.write(r"
            @java.lang.Override
            $deprecation$public $value_type$ get$capitalized_name$OrThrow(
                $key_type$ key) {
              $key_null_check$
              java.util.Map<$boxed_key_type$, $value_interface_type$> map = internalGetMutable$capitalized_name$().ensureBuilderMap();
              if (!map.containsKey(key)) {
                throw new java.lang.IllegalArgumentException();
              }
              return $name$Converter.build(map.get(key));
            }
        ");
    }
}

impl FieldTemplates for Map {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        self.interface_get_count_method(f, p);
        self.interface_contains_method(f, p);
        self.interface_get_map_method(f, p);
        self.interface_get_or_default_method(f, p);
        self.interface_get_or_throw_method(f, p);
        self.interface_get_value_map_method(f, p);
        self.interface_get_value_or_default_method(f, p);
        self.interface_get_value_or_throw_method(f, p);
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r#"
            private static final class $capitalized_name$DefaultEntryHolder {
              static final com.google.protobuf.MapEntry<
                  $type_parameters$> defaultEntry =
                      com.google.protobuf.MapEntry
                      .<$type_parameters$>newDefaultInstance(
                          $descriptor$
                          $key_wire_type$,
                          $key_default_value$,
                          $value_wire_type$,
                          $value_default_value$);
            }
            @SuppressWarnings("serial")
            private com.google.protobuf.MapField<
                $type_parameters$> $name$_;
            private com.google.protobuf.MapField<$type_parameters$>
            internalGet$capitalized_name$() {
              if ($name$_ == null) {
                return com.google.protobuf.MapField.emptyMapField(
                    $map_field_parameter$);
              }
              return $name$_;
            }
        "#,
        );
        if f.map_value_type() == JavaType::Enum {
            p.write(
                r"
                private static final
                com.google.protobuf.Internal.MapAdapter.Converter<
                    java.lang.Integer, $value_enum_type$> $name$ValueConverter =
                        com.google.protobuf.Internal.MapAdapter.newEnumConverter(
                            $value_enum_type$.internalGetValueMap(),
                            $unrecognized_value$);
                private static final java.util.Map<$boxed_key_type$, $value_enum_type$>
                internalGetAdapted$capitalized_name$Map(
                    java.util.Map<$boxed_key_type$, $boxed_value_type$> map) {
                  return new com.google.protobuf.Internal.MapAdapter<
                      $boxed_key_type$, $value_enum_type$, java.lang.Integer>(
                          map, $name$ValueConverter);
                }
            ",
            );
        }
        self.map_getters(f, p);
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        if f.map_value_type() == JavaType::Message {
            return self.message_map_builder_members(f, p);
        }
        p.write(
            r"
            private com.google.protobuf.MapField<
                $type_parameters$> $name$_;
            $deprecation$private com.google.protobuf.MapField<$type_parameters$>
                internalGet$capitalized_name$() {
              if ($name$_ == null) {
                return com.google.protobuf.MapField.emptyMapField(
                    $map_field_parameter$);
              }
              return $name$_;
            }
            $deprecation$private com.google.protobuf.MapField<$type_parameters$>
                internalGetMutable$capitalized_name$() {
              if ($name$_ == null) {
                $name$_ = com.google.protobuf.MapField.newMapField(
                    $map_field_parameter$);
              }
              if (!$name$_.isMutable()) {
                $name$_ = $name$_.copy();
              }
              $set_has_field_bit$
              $on_changed$
              return $name$_;
            }
        ",
        );
        self.map_getters(f, p);
        self.builder_clear_method(f, p);
        self.builder_remove_method(f, p);
        self.builder_put_method(f, p);
        self.builder_put_all_method(f, p);
        self.builder_put_value_method(f, p);
        self.builder_put_all_value_method(f, p);
    }

    fn builder_clear_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("internalGetMutable$capitalized_name$().clear();\n");
    }

    fn merging_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if (other.get$capitalized_name$Count() > 0) {
              internalGetMutable$capitalized_name$().mergeFrom(
                  other.internalGet$capitalized_name$());
              $set_has_field_bit$
            }
        ",
        );
    }

    fn building_code(&self, f: &FieldInfo, p: &mut Printer) {
        if f.map_value_type() == JavaType::Message {
            p.write(
                r"
                if ($get_has_field_bit_from_local$) {
                  result.$name$_ = internalGet$capitalized_name$().build($map_field_parameter$);
                }
            ",
            );
            return;
        }
        p.write(
            r"
            if ($get_has_field_bit_from_local$) {
              result.$name$_ = internalGet$capitalized_name$();
              result.$name$_.makeImmutable();
            }
        ",
        );
    }

    fn builder_parsing_code(&self, f: &FieldInfo, p: &mut Printer) {
        let java_type = f.map_value_type();
        if java_type == JavaType::Message {
            p.write(
                r"
                com.google.protobuf.MapEntry<$type_parameters$>
                $name$__ = input.readMessage(
                    $default_entry$.getParserForType(), extensionRegistry);
                internalGetMutable$capitalized_name$().ensureBuilderMap().put(
                    $name$__.getKey(), $name$__.getValue());
                $set_has_field_bit$
            ",
            );
            return;
        }
        if !f.map_has_unknown_enum_values() && java_type == JavaType::Enum {
            p.write(
                r"
                com.google.protobuf.ByteString bytes = input.readBytes();
                com.google.protobuf.MapEntry<$type_parameters$>
                $name$__ = $default_entry$.getParserForType().parseFrom(bytes);
                if ($value_enum_type$.forNumber($name$__.getValue()) == null) {
                  mergeUnknownLengthDelimitedField($number$, bytes);
                } else {
                  internalGetMutable$capitalized_name$().getMutableMap().put(
                      $name$__.getKey(), $name$__.getValue());
                  $set_has_field_bit$
                }
            ",
            );
            return;
        }
        p.write(
            r"
            com.google.protobuf.MapEntry<$type_parameters$>
            $name$__ = input.readMessage(
                $default_entry$.getParserForType(), extensionRegistry);
            internalGetMutable$capitalized_name$().getMutableMap().put(
                $name$__.getKey(), $name$__.getValue());
            $set_has_field_bit$
        ",
        );
    }

    fn serialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if (get$capitalized_name$Count() > 0) {
              com.google.protobuf.GeneratedMessage
                .serialize$short_key_type$MapTo(
                  output,
                  internalGet$capitalized_name$(),
                  $default_entry$,
                  $number$);
            }
        ",
        );
    }

    fn serialized_size_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if (get$capitalized_name$Count() > 0) {
              for (java.util.Map.Entry<$type_parameters$> entry
                   : internalGet$capitalized_name$().getMap().entrySet()) {
                com.google.protobuf.MapEntry<$type_parameters$>
                $name$__ = $default_entry$.newBuilderForType()
                    .setKey(entry.getKey())
                    .setValue(entry.getValue())
                    .buildPartial();
                size += com.google.protobuf.CodedOutputStream
                    .computeMessageSize($number$, $name$__);
              }
            }
        ",
        );
    }

    fn equals_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if (!internalGet$capitalized_name$().equals(
                other.internalGet$capitalized_name$())) return false;
        ",
        );
    }

    fn hash_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if (get$capitalized_name$Count() > 0) {
              hash = (37 * hash) + $constant_name$;
              hash = (53 * hash) + internalGet$capitalized_name$().hashCode();
            }
        ",
        );
    }
}
