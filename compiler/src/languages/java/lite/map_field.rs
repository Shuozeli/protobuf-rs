//! Map fields for the lite runtime.

use super::field::FieldTemplates;
use crate::generator::Printer;
use crate::languages::java::field_info::FieldInfo;
use crate::languages::java::java_type::JavaType;
use crate::languages::java::template::Template;

/// A map field.
pub struct Map;

impl FieldTemplates for Map {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write("$deprecation$int get$capitalized_name$Count();\n");
        f.doc(p);
        p.write(
            r"
            $deprecation$boolean contains$capitalized_name$(
                $key_type$ key);
        ",
        );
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
            f.doc(p);
            p.write(
                r"
                $deprecation$$value_enum_type_pass_through_nullness$ get$capitalized_name$OrDefault(
                    $key_type$ key,
                    $value_enum_type_pass_through_nullness$         defaultValue);
            ",
            );
            f.doc(p);
            p.write(
                r"
                $deprecation$$value_enum_type$ get$capitalized_name$OrThrow(
                    $key_type$ key);
            ",
            );
            if f.map_has_unknown_enum_values() {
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
                f.doc(p);
                p.write(
                    r"
                    $deprecation$
                    $value_type_pass_through_nullness$ get$capitalized_name$ValueOrDefault(
                        $key_type$ key,
                        $value_type_pass_through_nullness$ defaultValue);
                ",
                );
                f.doc(p);
                p.write(
                    r"
                    $deprecation$
                    $value_type$ get$capitalized_name$ValueOrThrow(
                        $key_type$ key);
                ",
                );
            }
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
            f.doc(p);
            p.write(
                r"
                $deprecation$
                $value_type_pass_through_nullness$ get$capitalized_name$OrDefault(
                    $key_type$ key,
                    $value_type_pass_through_nullness$ defaultValue);
            ",
            );
            f.doc(p);
            p.write(
                r"
                $deprecation$
                $value_type$ get$capitalized_name$OrThrow(
                    $key_type$ key);
            ",
            );
        }
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private com.google.protobuf.MapFieldLite<
                $type_parameters$> $name$_ =
                    com.google.protobuf.MapFieldLite.emptyMapField();
            private com.google.protobuf.MapFieldLite<$type_parameters$>
            internalGet$capitalized_name$() {
              return $name$_;
            }
            private com.google.protobuf.MapFieldLite<$type_parameters$>
            internalGetMutable$capitalized_name$() {
              if (!$name$_.isMutable()) {
                $name$_ = $name$_.mutableCopy();
              }
              return $name$_;
            }
            @java.lang.Override
            $deprecation$
            public int get$capitalized_name$Count() {
              return internalGet$capitalized_name$().size();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$
            public boolean contains$capitalized_name$(
                $key_type$ key) {
              $key_null_check$
              return internalGet$capitalized_name$().containsKey(key);
            }
        ",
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
                /**
                 * Use {@link #get$capitalized_name$Map()} instead.
                 */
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
                $deprecation$
                public java.util.Map<$boxed_key_type$, $value_enum_type$>
                get$capitalized_name$Map() {
                  return java.util.Collections.unmodifiableMap(
                      new com.google.protobuf.Internal.MapAdapter<
                        $boxed_key_type$, $value_enum_type$, java.lang.Integer>(
                            internalGet$capitalized_name$(),
                            $name$ValueConverter));
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                @java.lang.Override
                $deprecation$
                public $value_enum_type_pass_through_nullness$ get$capitalized_name$OrDefault(
                    $key_type$ key,
                    $value_enum_type_pass_through_nullness$ defaultValue) {
                  $key_null_check$
                  java.util.Map<$boxed_key_type$, $boxed_value_type$> map =
                      internalGet$capitalized_name$();
                  return map.containsKey(key)
                         ? $name$ValueConverter.doForward(map.get(key))
                         : defaultValue;
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                @java.lang.Override
                $deprecation$
                public $value_enum_type$ get$capitalized_name$OrThrow(
                    $key_type$ key) {
                  $key_null_check$
                  java.util.Map<$boxed_key_type$, $boxed_value_type$> map =
                      internalGet$capitalized_name$();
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
                    $deprecation$
                    public java.util.Map<$boxed_key_type$, $boxed_value_type$>
                    get$capitalized_name$ValueMap() {
                      return java.util.Collections.unmodifiableMap(
                          internalGet$capitalized_name$());
                    }
                ",
                );
                f.doc(p);
                p.write(
                    r"
                    @java.lang.Override
                    $deprecation$
                    public $value_type_pass_through_nullness$ get$capitalized_name$ValueOrDefault(
                        $key_type$ key,
                        $value_type_pass_through_nullness$ defaultValue) {
                      $key_null_check$
                      java.util.Map<$boxed_key_type$, $boxed_value_type$> map =
                          internalGet$capitalized_name$();
                      return map.containsKey(key) ? map.get(key) : defaultValue;
                    }
                ",
                );
                f.doc(p);
                p.write(
                    r"
                    @java.lang.Override
                    $deprecation$
                    public $value_type$ get$capitalized_name$ValueOrThrow(
                        $key_type$ key) {
                      $key_null_check$
                      java.util.Map<$boxed_key_type$, $boxed_value_type$> map =
                          internalGet$capitalized_name$();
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
                $deprecation$
                public java.util.Map<$type_parameters$> get$capitalized_name$Map() {
                  return java.util.Collections.unmodifiableMap(
                      internalGet$capitalized_name$());
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                @java.lang.Override
                $deprecation$
                public $value_type_pass_through_nullness$ get$capitalized_name$OrDefault(
                    $key_type$ key,
                    $value_type_pass_through_nullness$ defaultValue) {
                  $key_null_check$
                  java.util.Map<$type_parameters$> map =
                      internalGet$capitalized_name$();
                  $boxed_value_type$ v = map.get(key);
                  return v != null ? v : defaultValue;
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                @java.lang.Override
                $deprecation$
                public $value_type$ get$capitalized_name$OrThrow(
                    $key_type$ key) {
                  $key_null_check$
                  java.util.Map<$type_parameters$> map =
                      internalGet$capitalized_name$();
                  $boxed_value_type$ v = map.get(key);
                  if (v == null) {
                    throw new java.lang.IllegalArgumentException();
                  }
                  return v;
                }
            ",
            );
        }
        if f.map_value_type() == JavaType::Enum {
            f.doc(p);
            p.write(
                r"
                private java.util.Map<$boxed_key_type$, $value_enum_type$>
                getMutable$capitalized_name$Map() {
                  return new com.google.protobuf.Internal.MapAdapter<
                      $boxed_key_type$, $value_enum_type$, java.lang.Integer>(
                          internalGetMutable$capitalized_name$(),
                          $name$ValueConverter);
                }
            ",
            );
            if f.map_has_unknown_enum_values() {
                f.doc(p);
                p.write(
                    r"
                    private java.util.Map<$boxed_key_type$, $boxed_value_type$>
                    getMutable$capitalized_name$ValueMap() {
                      return internalGetMutable$capitalized_name$();
                    }
                ",
                );
            }
        } else {
            f.doc(p);
            p.write(
                r"
                private java.util.Map<$type_parameters$>
                getMutable$capitalized_name$Map() {
                  return internalGetMutable$capitalized_name$();
                }
            ",
            );
        }
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            @java.lang.Override
            $deprecation$
            public int get$capitalized_name$Count() {
              return instance.get$capitalized_name$Map().size();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$
            public boolean contains$capitalized_name$(
                $key_type$ key) {
              $key_null_check$
              return instance.get$capitalized_name$Map().containsKey(key);
            }
            $deprecation$
            public Builder clear$capitalized_name$() {
              copyOnWrite();
              instance.getMutable$capitalized_name$Map().clear();
              return this;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$
            public Builder remove$capitalized_name$(
                $key_type$ key) {
              $key_null_check$
              copyOnWrite();
              instance.getMutable$capitalized_name$Map().remove(key);
              return this;
            }
        ",
        );
        if f.map_value_type() == JavaType::Enum {
            p.write(
                r"
                /**
                 * Use {@link #get$capitalized_name$Map()} instead.
                 */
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
                $deprecation$
                public java.util.Map<$boxed_key_type$, $value_enum_type$>
                get$capitalized_name$Map() {
                  return java.util.Collections.unmodifiableMap(
                      instance.get$capitalized_name$Map());
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                @java.lang.Override
                $deprecation$
                public $value_enum_type_pass_through_nullness$ get$capitalized_name$OrDefault(
                    $key_type$ key,
                    $value_enum_type_pass_through_nullness$ defaultValue) {
                  $key_null_check$
                  java.util.Map<$boxed_key_type$, $value_enum_type$> map =
                      instance.get$capitalized_name$Map();
                  return map.containsKey(key)
                         ? map.get(key)
                         : defaultValue;
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                @java.lang.Override
                $deprecation$
                public $value_enum_type$ get$capitalized_name$OrThrow(
                    $key_type$ key) {
                  $key_null_check$
                  java.util.Map<$boxed_key_type$, $value_enum_type$> map =
                      instance.get$capitalized_name$Map();
                  if (!map.containsKey(key)) {
                    throw new java.lang.IllegalArgumentException();
                  }
                  return map.get(key);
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
                  copyOnWrite();
                  instance.getMutable$capitalized_name$Map().put(key, value);
                  return this;
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                $deprecation$public Builder putAll$capitalized_name$(
                    java.util.Map<$boxed_key_type$, $value_enum_type$> values) {
                  copyOnWrite();
                  instance.getMutable$capitalized_name$Map().putAll(values);
                  return this;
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
                    $deprecation$
                    public java.util.Map<$boxed_key_type$, $boxed_value_type$>
                    get$capitalized_name$ValueMap() {
                      return java.util.Collections.unmodifiableMap(
                          instance.get$capitalized_name$ValueMap());
                    }
                ",
                );
                f.doc(p);
                p.write(
                    r"
                    @java.lang.Override
                    $deprecation$
                    public $value_type_pass_through_nullness$ get$capitalized_name$ValueOrDefault(
                        $key_type$ key,
                        $value_type_pass_through_nullness$ defaultValue) {
                      $key_null_check$
                      java.util.Map<$boxed_key_type$, $boxed_value_type$> map =
                          instance.get$capitalized_name$ValueMap();
                      return map.containsKey(key) ? map.get(key) : defaultValue;
                    }
                ",
                );
                f.doc(p);
                p.write(
                    r"
                    @java.lang.Override
                    $deprecation$
                    public $value_type$ get$capitalized_name$ValueOrThrow(
                        $key_type$ key) {
                      $key_null_check$
                      java.util.Map<$boxed_key_type$, $boxed_value_type$> map =
                          instance.get$capitalized_name$ValueMap();
                      if (!map.containsKey(key)) {
                        throw new java.lang.IllegalArgumentException();
                      }
                      return map.get(key);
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
                      copyOnWrite();
                      instance.getMutable$capitalized_name$ValueMap().put(key, value);
                      return this;
                    }
                ",
                );
                f.doc(p);
                p.write(
                    r"
                    $deprecation$public Builder putAll$capitalized_name$Value(
                        java.util.Map<$boxed_key_type$, $boxed_value_type$> values) {
                      copyOnWrite();
                      instance.getMutable$capitalized_name$ValueMap().putAll(values);
                      return this;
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
                  return java.util.Collections.unmodifiableMap(
                      instance.get$capitalized_name$Map());
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                @java.lang.Override
                $deprecation$
                public $value_type_pass_through_nullness$ get$capitalized_name$OrDefault(
                    $key_type$ key,
                    $value_type_pass_through_nullness$ defaultValue) {
                  $key_null_check$
                  java.util.Map<$type_parameters$> map =
                      instance.get$capitalized_name$Map();
                  return map.containsKey(key) ? map.get(key) : defaultValue;
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                @java.lang.Override
                $deprecation$
                public $value_type$ get$capitalized_name$OrThrow(
                    $key_type$ key) {
                  $key_null_check$
                  java.util.Map<$type_parameters$> map =
                      instance.get$capitalized_name$Map();
                  if (!map.containsKey(key)) {
                    throw new java.lang.IllegalArgumentException();
                  }
                  return map.get(key);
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
                  copyOnWrite();
                  instance.getMutable$capitalized_name$Map().put(key, value);
                  return this;
                }
            ",
            );
            f.doc(p);
            p.write(
                r"
                $deprecation$public Builder putAll$capitalized_name$(
                    java.util.Map<$type_parameters$> values) {
                  copyOnWrite();
                  instance.getMutable$capitalized_name$Map().putAll(values);
                  return this;
                }
            ",
            );
        }
    }
}
