//! Enum fields for the lite runtime.

use super::field::FieldTemplates;
use crate::generator::Printer;
use crate::languages::java::doc_comment::{
    write_accessor, Accessor, AccessorDoc, Owner, Style, ValueForm,
};
use crate::languages::java::field_info::{extra_field_info, FieldInfo};
use crate::languages::java::template::Template;

/// A singular field.
pub struct Singular;

impl FieldTemplates for Singular {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.has_presence() {
            f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
            p.write("$deprecation$boolean has$capitalized_name$();\n");
        }
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Getter, Owner::Message);
            p.write("$deprecation$int get$capitalized_name$Value();\n");
        }
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write("$deprecation$$type$ get$capitalized_name$();\n");
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("private int $name$_;\n");
        extra_field_info(f, p);
        if f.field.has_presence() {
            f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public boolean has$capitalized_name$() {
                  return $is_field_present_message$;
                }
            ",
            );
        }
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Getter, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public int get$capitalized_name$Value() {
                  return $name$_;
                }
            ",
            );
        }
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              $type$ result = $type$.forNumber($name$_);
              return result == null ? $unknown$ : result;
            }
        ",
        );
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Setter, Owner::Private);
            p.write(
                r"
                private void set$capitalized_name$Value(int value) {
                  $set_has_field_bit_message$  $name$_ = value;
                }
            ",
            );
        }
        f.accessor_doc(p, Accessor::Setter, Owner::Private);
        p.write(
            r"
            private void set$capitalized_name$($type$ value) {
              $name$_ = value.getNumber();
              $set_has_field_bit_message$
            }
        ",
        );
        f.accessor_doc(p, Accessor::Clearer, Owner::Private);
        p.write(
            r"
            private void clear$capitalized_name$() {
              $clear_has_field_bit_message$
              $name$_ = $default_number$;
            }
        ",
        );
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.has_presence() {
            f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public boolean has$capitalized_name$() {
                  return instance.has$capitalized_name$();
                }
            ",
            );
        }
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Getter, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public int get$capitalized_name$Value() {
                  return instance.get$capitalized_name$Value();
                }
            ",
            );
            f.accessor_doc(p, Accessor::Setter, Owner::Builder);
            p.write(
                r"
                $deprecation$public Builder set$capitalized_name$Value(int value) {
                  copyOnWrite();
                  instance.set$capitalized_name$Value(value);
                  return this;
                }
            ",
            );
        }
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              return instance.get$capitalized_name$();
            }
        ",
        );
        f.enum_value_accessor_doc(p, Accessor::Setter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$($type$ value) {
              copyOnWrite();
              instance.set$capitalized_name$(value);
              return this;
            }
        ",
        );
        f.accessor_doc(p, Accessor::Clearer, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder clear$capitalized_name$() {
              copyOnWrite();
              instance.clear$capitalized_name$();
              return this;
            }
        ",
        );
    }

    fn initialization_code(&self, f: &FieldInfo, p: &mut Printer) {
        if !f.has_java_default() {
            p.write("$name$_ = $default_number$;\n");
        }
    }
}

/// A field in a oneof.
pub struct InOneof;

impl FieldTemplates for InOneof {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        Singular.interface_members(f, p);
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        extra_field_info(f, p);
        f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public boolean has$capitalized_name$() {
              return $has_oneof_case_message$;
            }
        ",
        );
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Getter, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public int get$capitalized_name$Value() {
                  if ($has_oneof_case_message$) {
                    return (java.lang.Integer) $oneof_name$_;
                  }
                  return $default_number$;
                }
            ",
            );
        }
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              if ($has_oneof_case_message$) {
                $type$ result = $type$.forNumber((java.lang.Integer) $oneof_name$_);
                return result == null ? $unknown$ : result;
              }
              return $default$;
            }
        ",
        );
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Setter, Owner::Private);
            p.write(
                r"
                private void set$capitalized_name$Value(int value) {
                  $set_oneof_case_message$;
                  $oneof_name$_ = value;
                }
            ",
            );
        }
        f.accessor_doc(p, Accessor::Setter, Owner::Private);
        p.write(
            r"
            private void set$capitalized_name$($type$ value) {
              $oneof_name$_ = value.getNumber();
              $set_oneof_case_message$;
            }
        ",
        );
        f.accessor_doc(p, Accessor::Clearer, Owner::Private);
        p.write(
            r"
            private void clear$capitalized_name$() {
              if ($has_oneof_case_message$) {
                $clear_oneof_case_message$;
                $oneof_name$_ = null;
              }
            }
        ",
        );
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public boolean has$capitalized_name$() {
              return instance.has$capitalized_name$();
            }
        ",
        );
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Getter, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public int get$capitalized_name$Value() {
                  return instance.get$capitalized_name$Value();
                }
            ",
            );
            f.enum_value_accessor_doc(p, Accessor::Setter, Owner::Builder);
            p.write(
                r"
                $deprecation$public Builder set$capitalized_name$Value(int value) {
                  copyOnWrite();
                  instance.set$capitalized_name$Value(value);
                  return this;
                }
            ",
            );
        }
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              return instance.get$capitalized_name$();
            }
        ",
        );
        f.accessor_doc(p, Accessor::Setter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$($type$ value) {
              copyOnWrite();
              instance.set$capitalized_name$(value);
              return this;
            }
        ",
        );
        f.accessor_doc(p, Accessor::Clearer, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder clear$capitalized_name$() {
              copyOnWrite();
              instance.clear$capitalized_name$();
              return this;
            }
        ",
        );
    }

    fn initialization_code(&self, f: &FieldInfo, p: &mut Printer) {
        Singular.initialization_code(f, p);
    }
}

/// A repeated field.
pub struct Repeated;

impl FieldTemplates for Repeated {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListGetter, Owner::Message);
        p.write("$deprecation$java.util.List<$type$> get$capitalized_name$List();\n");
        f.accessor_doc(p, Accessor::ListCount, Owner::Message);
        p.write("$deprecation$int get$capitalized_name$Count();\n");
        f.accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write("$deprecation$$type$ get$capitalized_name$(int index);\n");
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::ListGetter, Owner::Message);
            p.write(
                r"
                $deprecation$java.util.List<java.lang.Integer>
                get$capitalized_name$ValueList();
            ",
            );
            f.enum_value_accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
            p.write("$deprecation$int get$capitalized_name$Value(int index);\n");
        }
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private com.google.protobuf.Internal.IntList $name$_;
            private static final com.google.protobuf.Internal.IntListAdapter.IntConverter<
                $type$> $name$_converter_ =
                    new com.google.protobuf.Internal.IntListAdapter.IntConverter<
                        $type$>() {
                      @java.lang.Override
                      public $type$ convert(int from) {
                        $type$ result = $type$.forNumber(from);
                        return result == null ? $unknown$ : result;
                      }
                    };
        ",
        );
        extra_field_info(f, p);
        f.accessor_doc(p, Accessor::ListGetter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.util.List<$type$> get$capitalized_name$List() {
              return new com.google.protobuf.Internal.IntListAdapter<
                  $type$>($name$_, $name$_converter_);
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListCount, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public int get$capitalized_name$Count() {
              return $name$_.size();
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$(int index) {
              $type$ result = $type$.forNumber($name$_.getInt(index));
              return result == null ? $unknown$ : result;
            }
        ",
        );
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::ListGetter, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public java.util.List<java.lang.Integer>
                get$capitalized_name$ValueList() {
                  return $name$_;
                }
            ",
            );
            f.enum_value_accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public int get$capitalized_name$Value(int index) {
                  return $name$_.getInt(index);
                }
            ",
            );
        }
        if f.field.is_packed() && f.context.has_generated_methods() {
            p.write("private int $name$MemoizedSerializedSize;\n");
        }
        p.write(
            r"
            private void ensure$capitalized_name$IsMutable() {
              com.google.protobuf.Internal.IntList tmp = $name$_;
              if (!tmp.isModifiable()) {
                $name$_ =
                    com.google.protobuf.GeneratedMessageLite.mutableCopy(tmp);
              }
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListIndexedSetter, Owner::Private);
        p.write(
            r"
            private void set$capitalized_name$(
                int index, $type$ value) {
              java.util.Objects.requireNonNull(value);
              ensure$capitalized_name$IsMutable();
              $name$_.setInt(index, value.getNumber());
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListAdder, Owner::Private);
        p.write(
            r"
            private void add$capitalized_name$($type$ value) {
              java.util.Objects.requireNonNull(value);
              ensure$capitalized_name$IsMutable();
              $name$_.addInt(value.getNumber());
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListMultiAdder, Owner::Private);
        p.write(
            r"
            private void addAll$capitalized_name$(
                java.lang.Iterable<? extends $type$> values) {
              ensure$capitalized_name$IsMutable();
              for ($type$ value : values) {
                $name$_.addInt(value.getNumber());
              }
            }
        ",
        );
        // `protoc` mixes up the languages here.
        let doc = AccessorDoc {
            accessor: Accessor::Clearer,
            form: ValueForm::Value,
            owner: Owner::Message,
            style: Style::Kdoc,
        };
        write_accessor(f.context, f.id, doc, p);
        p.write(
            r"
            private void clear$capitalized_name$() {
              $name$_ = emptyIntList();
            }
        ",
        );
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Setter, Owner::Private);
            p.write(
                r"
                private void set$capitalized_name$Value(
                    int index, int value) {
                  ensure$capitalized_name$IsMutable();
                  $name$_.setInt(index, value);
                }
            ",
            );
            f.enum_value_accessor_doc(p, Accessor::ListAdder, Owner::Private);
            p.write(
                r"
                private void add$capitalized_name$Value(int value) {
                  ensure$capitalized_name$IsMutable();
                  $name$_.addInt(value);
                }
            ",
            );
            f.enum_value_accessor_doc(p, Accessor::ListMultiAdder, Owner::Private);
            p.write(
                r"
                private void addAll$capitalized_name$Value(
                    java.lang.Iterable<java.lang.Integer> values) {
                  ensure$capitalized_name$IsMutable();
                  for (int value : values) {
                    $name$_.addInt(value);
                  }
                }
            ",
            );
        }
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListGetter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.util.List<$type$> get$capitalized_name$List() {
              return instance.get$capitalized_name$List();
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListCount, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public int get$capitalized_name$Count() {
              return instance.get$capitalized_name$Count();
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$(int index) {
              return instance.get$capitalized_name$(index);
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListIndexedSetter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                int index, $type$ value) {
              copyOnWrite();
              instance.set$capitalized_name$(index, value);
              return this;
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListAdder, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder add$capitalized_name$($type$ value) {
              copyOnWrite();
              instance.add$capitalized_name$(value);
              return this;
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListMultiAdder, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder addAll$capitalized_name$(
                java.lang.Iterable<? extends $type$> values) {
              copyOnWrite();
              instance.addAll$capitalized_name$(values);  return this;
            }
        ",
        );
        f.accessor_doc(p, Accessor::Clearer, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder clear$capitalized_name$() {
              copyOnWrite();
              instance.clear$capitalized_name$();
              return this;
            }
        ",
        );
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::ListGetter, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public java.util.List<java.lang.Integer>
                get$capitalized_name$ValueList() {
                  return java.util.Collections.unmodifiableList(
                      instance.get$capitalized_name$ValueList());
                }
            ",
            );
            f.enum_value_accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public int get$capitalized_name$Value(int index) {
                  return instance.get$capitalized_name$Value(index);
                }
            ",
            );
            f.enum_value_accessor_doc(p, Accessor::ListIndexedSetter, Owner::Builder);
            p.write(
                r"
                $deprecation$public Builder set$capitalized_name$Value(
                    int index, int value) {
                  copyOnWrite();
                  instance.set$capitalized_name$Value(index, value);
                  return this;
                }
            ",
            );
            f.enum_value_accessor_doc(p, Accessor::ListAdder, Owner::Builder);
            p.write(
                r"
                $deprecation$public Builder add$capitalized_name$Value(int value) {
                  copyOnWrite();
                  instance.add$capitalized_name$Value(value);
                  return this;
                }
            ",
            );
            f.enum_value_accessor_doc(p, Accessor::ListMultiAdder, Owner::Builder);
            p.write(
                r"
                $deprecation$public Builder addAll$capitalized_name$Value(
                    java.lang.Iterable<java.lang.Integer> values) {
                  copyOnWrite();
                  instance.addAll$capitalized_name$Value(values);
                  return this;
                }
            ",
            );
        }
    }

    fn initialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = emptyIntList();\n");
    }
}
