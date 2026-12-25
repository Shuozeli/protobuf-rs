//! Enum fields.

use super::field::FieldTemplates;
use crate::generator::Printer;
use crate::languages::java::doc_comment::{Accessor, Owner};
use crate::languages::java::field_info::{extra_field_info, FieldInfo};
use crate::languages::java::template::Template;

/// A singular field.
pub struct Singular;

impl Singular {
    fn interface_has_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.has_presence() {
            f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
            p.write("$deprecation$boolean has$capitalized_name$();\n");
        }
    }

    fn interface_get_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Getter, Owner::Message);
            p.write("$deprecation$int get$capitalized_name$Value();\n");
        }
    }

    fn interface_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write("$deprecation$$type$ get$capitalized_name$();\n");
    }

    fn has_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.has_presence() {
            f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
            p.write(
                r"
                @java.lang.Override $deprecation$public boolean has$capitalized_name$() {
                  return $is_field_present$;
                }
            ",
            );
        }
    }

    fn get_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Getter, Owner::Message);
            p.write(
                r"
                @java.lang.Override $deprecation$public int get$capitalized_name$Value() {
                  return $name$_;
                }
            ",
            );
        }
    }

    fn get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override $deprecation$public $type$ get$capitalized_name$() {
              $type$ result = $type$.forNumber($name$_);
              return result == null ? $unknown$ : result;
            }
        ",
        );
    }

    fn builder_has_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.has_presence() {
            f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
            p.write(
                r"
                @java.lang.Override $deprecation$public boolean has$capitalized_name$() {
                  return $get_has_field_bit$;
                }
            ",
            );
        }
    }

    fn builder_get_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Getter, Owner::Message);
            p.write(
                r"
                @java.lang.Override $deprecation$public int get$capitalized_name$Value() {
                  return $name$_;
                }
            ",
            );
        }
    }

    fn builder_set_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Setter, Owner::Builder);
            p.write(
                r"
                $deprecation$public Builder set$capitalized_name$Value(int value) {
                  $name$_ = value;
                  $set_has_field_bit$
                  onChanged();
                  return this;
                }
            ",
            );
        }
    }

    fn builder_get_method(&self, f: &FieldInfo, p: &mut Printer) {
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
    }

    fn builder_set_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Setter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$($type$ value) {
              $null_check$
              $set_has_field_bit$
              $name$_ = value.getNumber();
              onChanged();
              return this;
            }
        ",
        );
    }

    fn builder_clear_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Clearer, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder clear$capitalized_name$() {
              $clear_has_field_bit$
              $name$_ = $default_number$;
              onChanged();
              return this;
            }
        ",
        );
    }
}

impl FieldTemplates for Singular {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        self.interface_has_method(f, p);
        self.interface_get_value_method(f, p);
        self.interface_get_method(f, p);
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("private int $name$_ = $default_number$;\n");
        extra_field_info(f, p);
        self.has_method(f, p);
        self.get_value_method(f, p);
        self.get_method(f, p);
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("private int $name$_ = $default_number$;\n");
        self.builder_has_method(f, p);
        self.builder_get_value_method(f, p);
        self.builder_set_value_method(f, p);
        self.builder_get_method(f, p);
        self.builder_set_method(f, p);
        self.builder_clear_method(f, p);
    }

    fn initialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = $default_number$;\n");
    }

    fn builder_clear_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = $default_number$;\n");
    }

    fn merging_code(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.has_presence() {
            p.write("if (other.has$capitalized_name$()) {\n");
        } else {
            p.write("if (other.$name$_ != $default_number$) {\n");
        }
        p.indent();
        if f.has_unknown_enum_values() {
            p.write("set$capitalized_name$Value(other.get$capitalized_name$Value());\n");
        } else {
            p.write("set$capitalized_name$(other.get$capitalized_name$());\n");
        }
        p.outdent();
        p.write("}\n");
    }

    fn building_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($get_has_field_bit_from_local$) {
              result.$name$_ = $name$_;
              $set_has_field_bit_to_local$;
            }
        ",
        );
    }

    fn builder_parsing_code(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            p.write(
                r"
                $name$_ = input.readEnum();
                $set_has_field_bit$
            ",
            );
        } else {
            p.write(
                r"
                int tmpRaw = input.readEnum();
                $type$ tmpValue =
                    $type$.forNumber(tmpRaw);
                if (tmpValue == null) {
                  mergeUnknownVarintField($number$, tmpRaw);
                } else {
                  $name$_ = tmpRaw;
                  $set_has_field_bit$
                }
            ",
            );
        }
    }

    fn serialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($is_field_present$) {
              output.writeEnum($number$, $name$_);
            }
        ",
        );
    }

    fn serialized_size_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($is_field_present$) {
              size += com.google.protobuf.CodedOutputStream
                .computeEnumSize($number$, $name$_);
            }
        ",
        );
    }

    fn equals_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("if ($name$_ != other.$name$_) return false;\n");
    }

    fn hash_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            hash = (37 * hash) + $constant_name$;
            hash = (53 * hash) + $name$_;
        ",
        );
    }
}

/// A field in a oneof.
pub struct InOneof;

impl InOneof {
    fn has_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
        p.write(
            r"
            $deprecation$public boolean has$capitalized_name$() {
              return $has_oneof_case_message$;
            }
        ",
        );
    }

    fn get_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Getter, Owner::Message);
            p.write(
                r"
                $deprecation$public int get$capitalized_name$Value() {
                  if ($has_oneof_case_message$) {
                    return (java.lang.Integer) $oneof_name$_;
                  }
                  return $default_number$;
                }
            ",
            );
        }
    }

    fn get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            $deprecation$public $type$ get$capitalized_name$() {
              if ($has_oneof_case_message$) {
                $type$ result = $type$.forNumber(
                    (java.lang.Integer) $oneof_name$_);
                return result == null ? $unknown$ : result;
              }
              return $default$;
            }
        ",
        );
    }

    fn builder_has_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public boolean has$capitalized_name$() {
              return $has_oneof_case_message$;
            }
        ",
        );
    }

    fn builder_get_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Getter, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public int get$capitalized_name$Value() {
                  if ($has_oneof_case_message$) {
                    return ((java.lang.Integer) $oneof_name$_).intValue();
                  }
                  return $default_number$;
                }
            ",
            );
        }
    }

    fn builder_set_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::Setter, Owner::Builder);
            p.write(
                r"
                $deprecation$public Builder set$capitalized_name$Value(int value) {
                  switch ($oneof_name$Case_) {
                  default:
                    clear$oneof_capitalized_name$HasBits(); // fallthrough
                  case 0:
                    $set_oneof_case_message$;
                    $set_has_field_bit$ // fallthrough
                  case $number$:
                    break;
                  }
                  $oneof_name$_ = value;
                  onChanged();
                  return this;
                }
            ",
            );
        }
    }

    fn builder_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              if ($has_oneof_case_message$) {
                $type$ result = $type$.forNumber(
                    (java.lang.Integer) $oneof_name$_);
                return result == null ? $unknown$ : result;
              }
              return $default$;
            }
        ",
        );
    }

    fn builder_set_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Setter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$($type$ value) {
              $null_check$
              switch ($oneof_name$Case_) {
              default:
                clear$oneof_capitalized_name$HasBits(); // fallthrough
              case 0:
                $set_oneof_case_message$;
                $set_has_field_bit$ // fallthrough
              case $number$:
                break;
              }
              $oneof_name$_ = value.getNumber();
              onChanged();
              return this;
            }
        ",
        );
    }

    fn builder_clear_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Clearer, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder clear$capitalized_name$() {
              if ($has_oneof_case_message$) {
                $clear_oneof_case_message$;
                $clear_has_field_bit$
                $oneof_name$_ = null;
                onChanged();
              }
              return this;
            }
        ",
        );
    }

    fn builder_parse_method(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private void parse$capitalized_name$(
                com.google.protobuf.CodedInputStream input)
                throws java.io.IOException {
        ",
        );
        p.indent();
        if f.has_unknown_enum_values() {
            p.write(
                r"
                int rawValue = input.readEnum();
                switch ($oneof_name$Case_) {
                default:
                  clear$oneof_capitalized_name$HasBits(); // fallthrough
                case 0:
                  $set_oneof_case_message$;
                  $set_has_field_bit$ // fallthrough
                case $number$:
                  break;
                }
                $oneof_name$_ = rawValue;
            ",
            );
        } else {
            p.write(
                r"
                int rawValue = input.readEnum();
                $type$ value =
                    $type$.forNumber(rawValue);
                if (value == null) {
                  mergeUnknownVarintField($number$, rawValue);
                } else {
                  switch ($oneof_name$Case_) {
                  default:
                    clear$oneof_capitalized_name$HasBits(); // fallthrough
                  case 0:
                    $set_oneof_case_message$;
                    $set_has_field_bit$ // fallthrough
                  case $number$:
                    break;
                  }
                  $oneof_name$_ = rawValue;
                }
            ",
            );
        }
        p.outdent();
        p.write("}\n");
    }
}

impl FieldTemplates for InOneof {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        Singular.interface_members(f, p);
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        extra_field_info(f, p);
        self.has_method(f, p);
        self.get_value_method(f, p);
        self.get_method(f, p);
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        self.builder_has_method(f, p);
        self.builder_get_value_method(f, p);
        self.builder_set_value_method(f, p);
        self.builder_get_method(f, p);
        self.builder_set_method(f, p);
        self.builder_clear_method(f, p);
        self.builder_parse_method(f, p);
    }

    fn merging_code(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            p.write("set$capitalized_name$Value(other.get$capitalized_name$Value());\n");
        } else {
            p.write("set$capitalized_name$(other.get$capitalized_name$());\n");
        }
    }

    fn builder_parsing_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("parse$capitalized_name$(input);\n");
    }

    fn serialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($has_oneof_case_message$) {
              output.writeEnum($number$, ((java.lang.Integer) $oneof_name$_));
            }
        ",
        );
    }

    fn serialized_size_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($has_oneof_case_message$) {
              size += com.google.protobuf.CodedOutputStream
                .computeEnumSize($number$, ((java.lang.Integer) $oneof_name$_));
            }
        ",
        );
    }

    fn equals_code(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            p.write(
                r"
                if (get$capitalized_name$Value()
                    != other.get$capitalized_name$Value()) return false;
            ",
            );
        } else {
            p.write(
                r"
                if (!get$capitalized_name$()
                    .equals(other.get$capitalized_name$())) return false;
            ",
            );
        }
    }

    fn hash_code(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            p.write(
                r"
                hash = (37 * hash) + $constant_name$;
                hash = (53 * hash) + get$capitalized_name$Value();
            ",
            );
        } else {
            p.write(
                r"
                hash = (37 * hash) + $constant_name$;
                hash = (53 * hash) + get$capitalized_name$().getNumber();
            ",
            );
        }
    }
}

/// A repeated field.
pub struct Repeated;

impl Repeated {
    fn interface_get_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListGetter, Owner::Message);
        p.write("$deprecation$java.util.List<$type$> get$capitalized_name$List();\n");
    }

    fn interface_get_count_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListCount, Owner::Message);
        p.write("$deprecation$int get$capitalized_name$Count();\n");
    }

    fn interface_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write("$deprecation$$type$ get$capitalized_name$(int index);\n");
    }

    fn interface_get_value_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::ListGetter, Owner::Message);
            p.write(
                r"
                $deprecation$java.util.List<java.lang.Integer>
                get$capitalized_name$ValueList();
            ",
            );
        }
    }

    fn interface_get_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
            p.write("$deprecation$int get$capitalized_name$Value(int index);\n");
        }
    }

    fn get_list_method(&self, f: &FieldInfo, p: &mut Printer) {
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
    }

    fn get_count_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListCount, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public int get$capitalized_name$Count() {
              return $name$_.size();
            }
        ",
        );
    }

    fn get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$(int index) {
              return $name$_converter_.convert($name$_.getInt(index));
            }
        ",
        );
    }

    fn get_value_list_method(&self, f: &FieldInfo, p: &mut Printer) {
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
        }
    }

    fn get_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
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
    }

    fn ensure_is_mutable_method(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private $field_list_type$ $name$_ = $empty_list$;
            private void ensure$capitalized_name$IsMutable(int capacity) {
              if (!$name$_.isModifiable()) {
                $name$_ = makeMutableCopy($name$_, capacity);
              }
              $set_has_field_bit$
            }
        ",
        );
    }

    fn builder_get_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListGetter, Owner::Message);
        p.write(
            r"
            $deprecation$public java.util.List<$type$> get$capitalized_name$List() {
              return new com.google.protobuf.Internal.IntListAdapter<
                  $type$>($name$_, $name$_converter_);
            }
        ",
        );
    }

    fn builder_get_count_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListCount, Owner::Message);
        p.write(
            r"
            $deprecation$public int get$capitalized_name$Count() {
              return $name$_.size();
            }
        ",
        );
    }

    fn builder_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write(
            r"
            $deprecation$public $type$ get$capitalized_name$(int index) {
              return $name$_converter_.convert($name$_.getInt(index));
            }
        ",
        );
    }

    fn builder_set_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListIndexedSetter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                int index, $type$ value) {
              $null_check$
              ensure$capitalized_name$IsMutable(/* capacity= */ -1);
              $name$_.setInt(index, value.getNumber());
              onChanged();
              return this;
            }
        ",
        );
    }

    fn builder_add_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListAdder, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder add$capitalized_name$($type$ value) {
              $null_check$
              ensure$capitalized_name$IsMutable(/* capacity= */ -1);
              $name$_.addInt(value.getNumber());
              onChanged();
              return this;
            }
        ",
        );
    }

    fn builder_add_all_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListMultiAdder, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder addAll$capitalized_name$(
                java.lang.Iterable<? extends $type$> values) {
              ensure$capitalized_name$IsMutable(/* capacity= */ -1);
              for ($type$ value : values) {
                $name$_.addInt(value.getNumber());
              }
              onChanged();
              return this;
            }
        ",
        );
    }

    fn builder_clear_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Clearer, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder clear$capitalized_name$() {
              $name$_ = $empty_list$;
              $clear_has_field_bit$
              $on_changed$
              return this;
            }
        ",
        );
    }

    fn builder_get_value_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::ListGetter, Owner::Message);
            p.write(
                r"
                $deprecation$public java.util.List<java.lang.Integer>
                get$capitalized_name$ValueList() {
                  $name$_.makeImmutable();
                  return $name$_;
                }
            ",
            );
        }
    }

    fn builder_get_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
            p.write(
                r"
                $deprecation$public int get$capitalized_name$Value(int index) {
                  return $name$_.getInt(index);
                }
            ",
            );
        }
    }

    fn builder_set_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::ListIndexedSetter, Owner::Builder);
            p.write(
                r"
                $deprecation$public Builder set$capitalized_name$Value(
                    int index, int value) {
                  ensure$capitalized_name$IsMutable(/* capacity= */ -1);
                  $name$_.setInt(index, value);
                  onChanged();
                  return this;
                }
            ",
            );
        }
    }

    fn builder_add_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::ListAdder, Owner::Builder);
            p.write(
                r"
                $deprecation$public Builder add$capitalized_name$Value(int value) {
                  ensure$capitalized_name$IsMutable(/* capacity= */ -1);
                  $name$_.addInt(value);
                  onChanged();
                  return this;
                }
            ",
            );
        }
    }

    fn builder_add_all_value_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            f.enum_value_accessor_doc(p, Accessor::ListMultiAdder, Owner::Builder);
            p.write(
                r"
                $deprecation$public Builder addAll$capitalized_name$Value(
                    java.lang.Iterable<java.lang.Integer> values) {
                  ensure$capitalized_name$IsMutable(/* capacity= */ -1);
                  for (int value : values) {
                    $name$_.addInt(value);
                  }
                  onChanged();
                  return this;
                }
            ",
            );
        }
    }
}

impl FieldTemplates for Repeated {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        self.interface_get_list_method(f, p);
        self.interface_get_count_method(f, p);
        self.interface_get_method(f, p);
        self.interface_get_value_list_method(f, p);
        self.interface_get_value_method(f, p);
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r#"
            @SuppressWarnings("serial")
            private com.google.protobuf.Internal.IntList $name$_ =
                $empty_list$;
            private static final     com.google.protobuf.Internal.IntListAdapter.IntConverter<
                $type$> $name$_converter_ =
                    new com.google.protobuf.Internal.IntListAdapter.IntConverter<
                        $type$>() {
                      public $type$ convert(int from) {
                        $type$ result = $type$.forNumber(from);
                        return result == null ? $unknown$ : result;
                      }
                    };
        "#,
        );
        extra_field_info(f, p);
        self.get_list_method(f, p);
        self.get_count_method(f, p);
        self.get_method(f, p);
        self.get_value_list_method(f, p);
        self.get_value_method(f, p);
        if f.field.is_packed() {
            p.write("private int $name$MemoizedSerializedSize;\n");
        }
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        self.ensure_is_mutable_method(f, p);
        self.builder_get_list_method(f, p);
        self.builder_get_count_method(f, p);
        self.builder_get_method(f, p);
        self.builder_set_method(f, p);
        self.builder_add_method(f, p);
        self.builder_add_all_method(f, p);
        self.builder_clear_method(f, p);
        self.builder_get_value_list_method(f, p);
        self.builder_get_value_method(f, p);
        self.builder_set_value_method(f, p);
        self.builder_add_value_method(f, p);
        self.builder_add_all_value_method(f, p);
    }

    fn initialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = $empty_list$;\n");
    }

    fn builder_clear_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = $empty_list$;\n");
    }

    fn merging_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if (!other.$name$_.isEmpty()) {
              if ($name$_.isEmpty()) {
                $name$_ = other.$name$_;
                $name_make_immutable$;
                $set_has_field_bit$
              } else {
                ensure$capitalized_name$IsMutable(/* capacity= */ -1);
                $name$_.addAll(other.$name$_);
              }
              $on_changed$
            }
        ",
        );
    }

    fn building_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($get_has_field_bit_from_local$) {
              $name_make_immutable$;
              result.$name$_ = $name$_;
            }
        ",
        );
    }

    fn builder_parsing_code(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            p.write(
                r"
                int tmpRaw = input.readEnum();
                ensure$capitalized_name$IsMutable(/* capacity= */ -1);
                $name$_.addInt(tmpRaw);
            ",
            );
        } else {
            p.write(
                r"
                int tmpRaw = input.readEnum();
                $type$ tmpValue =
                    $type$.forNumber(tmpRaw);
                if (tmpValue == null) {
                  mergeUnknownVarintField($number$, tmpRaw);
                } else {
                  ensure$capitalized_name$IsMutable(/* capacity= */ -1);
                  $name$_.addInt(tmpRaw);
                }
            ",
            );
        }
    }

    fn builder_parsing_code_from_packed(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_unknown_enum_values() {
            p.write(
                r"
                int length = input.readRawVarint32();
                int limit = input.pushLimit(length);
                int count = input.countPackedVarints(length);
                ensure$capitalized_name$IsMutable(count);
                while (input.getBytesUntilLimit() > 0) {
                  $name$_.addInt(input.readEnum());
                }
                input.popLimit(limit);
            ",
            );
        } else {
            p.write(
                r"
                int length = input.readRawVarint32();
                int limit = input.pushLimit(length);
                int count = input.countPackedVarints(length);
                ensure$capitalized_name$IsMutable(count);
                while (input.getBytesUntilLimit() > 0) {
                  int tmpRaw = input.readEnum();
                  $type$ tmpValue =
                      $type$.forNumber(tmpRaw);
                  if (tmpValue == null) {
                    mergeUnknownVarintField($number$, tmpRaw);
                  } else {
                    $name$_.addInt(tmpRaw);
                  }
                }
                input.popLimit(limit);
            ",
            );
        }
    }

    fn serialization_code(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.is_packed() {
            p.write(
                r"
                if (!$name$_.isEmpty()) {
                  output.writeUInt32NoTag($tag$);
                  output.writeUInt32NoTag($name$MemoizedSerializedSize);
                  for (int i = 0; i < $name$_.size(); i++) {
                    output.writeEnumNoTag($name$_.getInt(i));
                  }
                }
            ",
            );
        } else {
            p.write(
                r"
                for (int i = 0; i < $name$_.size(); i++) {
                  output.writeEnum($number$, $name$_.getInt(i));
                }
            ",
            );
        }
    }

    fn serialized_size_code(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            {
              int dataSize = 0;
        ",
        );
        p.indent();
        p.write("if (!$name$_.isEmpty()) {\n");
        p.indent();
        p.write(
            r"
            for (int i = 0; i < $name$_.size(); i++) {
              dataSize += com.google.protobuf.CodedOutputStream
                .computeEnumSizeNoTag($name$_.getInt(i));
            }
            size += dataSize;
        ",
        );
        if f.field.is_packed() {
            p.write(
                r"
                size += $tag_size$;
                size += com.google.protobuf.CodedOutputStream
                  .computeUInt32SizeNoTag(dataSize);
            ",
            );
        } else {
            p.write("size += $tag_size$ * $name$_.size();\n");
        }
        p.outdent();
        p.write("}\n");
        if f.field.is_packed() {
            p.write("$name$MemoizedSerializedSize = dataSize;\n");
        }
        p.outdent();
        p.write("}\n");
    }

    fn equals_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("if (!$name$_.equals(other.$name$_)) return false;\n");
    }

    fn hash_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if (get$capitalized_name$Count() > 0) {
              hash = (37 * hash) + $constant_name$;
              hash = (53 * hash) + $name$_.hashCode();
            }
        ",
        );
    }
}
