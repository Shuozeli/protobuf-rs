//! Fields with numbers, bools and `bytes`.

use super::field::FieldTemplates;
use crate::generator::Printer;
use crate::languages::java::doc_comment::{Accessor, Owner};
use crate::languages::java::field_info::{extra_field_info, FieldInfo};
use crate::languages::java::java_type::JavaType;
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

    fn interface_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write("$deprecation$$type$ get$capitalized_name$();\n");
    }

    fn has_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.has_presence() {
            f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public boolean has$capitalized_name$() {
                  return $is_field_present$;
                }
            ",
            );
        }
    }

    fn get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              return $name$_;
            }
        ",
        );
    }

    fn builder_has_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.has_presence() {
            f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
            p.write(
                r"
                @java.lang.Override
                $deprecation$public boolean has$capitalized_name$() {
                  return $get_has_field_bit$;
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
              return $name$_;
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
              $name$_ = value;
              $set_has_field_bit$
              $on_changed$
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
        ",
        );
        let java_type = f.java_type();
        if java_type == JavaType::String || java_type == JavaType::Bytes {
            p.write("  $name$_ = getDefaultInstance().get$capitalized_name$();\n");
        } else {
            p.write("  $name$_ = $default$;\n");
        }
        p.write(
            r"
              $on_changed$
              return this;
            }
        ",
        );
    }
}

impl FieldTemplates for Singular {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        self.interface_has_method(f, p);
        self.interface_get_method(f, p);
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("private $field_type$ $name$_ = $default$;\n");
        extra_field_info(f, p);
        self.has_method(f, p);
        self.get_method(f, p);
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("private $field_type$ $name$_ $default_init$;\n");
        self.builder_has_method(f, p);
        self.builder_get_method(f, p);
        self.builder_set_method(f, p);
        self.builder_clear_method(f, p);
    }

    fn initialization_code(&self, f: &FieldInfo, p: &mut Printer) {
        if !f.has_java_default() {
            p.write("$name$_ = $default$;\n");
        }
    }

    fn builder_clear_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = $default$;\n");
    }

    fn merging_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($is_other_field_present$) {
              set$capitalized_name$(other.get$capitalized_name$());
            }
        ",
        );
    }

    fn building_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($get_has_field_bit_from_local$) {
              result.$name$_ = $name$_;
        ",
        );
        p.write("  $set_has_field_bit_to_local$\n}\n");
    }

    fn builder_parsing_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            $name$_ = input.read$capitalized_type$();
            $set_has_field_bit$
        ",
        );
    }

    fn serialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($is_field_present$) {
              output.write$capitalized_type$($number$, $name$_);
            }
        ",
        );
    }

    fn serialized_size_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($is_field_present$) {
              size += com.google.protobuf.CodedOutputStream
                .compute$capitalized_type$Size($number$, $name$_);
            }
        ",
        );
    }

    fn equals_code(&self, f: &FieldInfo, p: &mut Printer) {
        match f.java_type() {
            JavaType::Int | JavaType::Long | JavaType::Boolean => {
                p.write(
                    r"
                    if (get$capitalized_name$()
                        != other.get$capitalized_name$()) return false;
                ",
                );
            }
            JavaType::Float => {
                p.write(
                    r"
                    if (java.lang.Float.floatToIntBits(get$capitalized_name$())
                        != java.lang.Float.floatToIntBits(
                            other.get$capitalized_name$())) return false;
                ",
                );
            }
            JavaType::Double => {
                p.write(
                    r"
                    if (java.lang.Double.doubleToLongBits(get$capitalized_name$())
                        != java.lang.Double.doubleToLongBits(
                            other.get$capitalized_name$())) return false;
                ",
                );
            }
            JavaType::String | JavaType::Bytes => {
                p.write(
                    r"
                    if (!get$capitalized_name$()
                        .equals(other.get$capitalized_name$())) return false;
                ",
                );
            }
            _ => {}
        }
    }

    fn hash_code(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("hash = (37 * hash) + $constant_name$;\n");
        match f.java_type() {
            JavaType::Int => {
                p.write("hash = (53 * hash) + get$capitalized_name$();\n");
            }
            JavaType::Long => {
                p.write(
                    r"
                    hash = (53 * hash) + com.google.protobuf.Internal.hashLong(
                        get$capitalized_name$());
                ",
                );
            }
            JavaType::Boolean => {
                p.write(
                    r"
                    hash = (53 * hash) + com.google.protobuf.Internal.hashBoolean(
                        get$capitalized_name$());
                ",
                );
            }
            JavaType::Float => {
                p.write(
                    r"
                    hash = (53 * hash) + java.lang.Float.floatToIntBits(
                        get$capitalized_name$());
                ",
                );
            }
            JavaType::Double => {
                p.write(
                    r"
                    hash = (53 * hash) + com.google.protobuf.Internal.hashLong(
                        java.lang.Double.doubleToLongBits(get$capitalized_name$()));
                ",
                );
            }
            JavaType::String | JavaType::Bytes => {
                p.write("hash = (53 * hash) + get$capitalized_name$().hashCode();\n");
            }
            _ => {}
        }
    }
}

/// A field in a oneof.
pub struct InOneof;

impl InOneof {
    fn has_method(&self, f: &FieldInfo, p: &mut Printer) {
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

    fn get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              if ($has_oneof_case_message$) {
                return ($boxed_type$) $oneof_name$_;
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
            $deprecation$public boolean has$capitalized_name$() {
              return $has_oneof_case_message$;
            }
        ",
        );
    }

    fn builder_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            $deprecation$public $type$ get$capitalized_name$() {
              if ($has_oneof_case_message$) {
                return ($boxed_type$) $oneof_name$_;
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
              $oneof_name$_ = value;
              $on_changed$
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
                $on_changed$
              }
              return this;
            }
        ",
        );
    }

    fn builder_parse_method(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private void parse$capitalized_name$(
                com.google.protobuf.CodedInputStream input)
                throws java.io.IOException {
              $oneof_name$_ = input.read$capitalized_type$();
              switch ($oneof_name$Case_) {
              default:
                clear$oneof_capitalized_name$HasBits(); // fallthrough
              case 0:
                $set_oneof_case_message$;
                $set_has_field_bit$ // fallthrough
              case $number$:
                break;
              }
            }
        ",
        );
    }
}

impl FieldTemplates for InOneof {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        Singular.interface_members(f, p);
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        extra_field_info(f, p);
        self.has_method(f, p);
        self.get_method(f, p);
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        self.builder_has_method(f, p);
        self.builder_get_method(f, p);
        self.builder_set_method(f, p);
        self.builder_clear_method(f, p);
        self.builder_parse_method(f, p);
    }

    fn merging_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("set$capitalized_name$(other.get$capitalized_name$());\n");
    }

    fn builder_parsing_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("parse$capitalized_name$(input);\n");
    }

    fn serialization_code(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($has_oneof_case_message$) {
              output.write$capitalized_type$(
        ",
        );
        if f.java_type() == JavaType::Bytes {
            p.write("      $number$, ($type$) $oneof_name$_);\n");
        } else {
            p.write("      $number$, ($type$)(($boxed_type$) $oneof_name$_));\n");
        }
        p.write("}\n");
    }

    fn serialized_size_code(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($has_oneof_case_message$) {
              size += com.google.protobuf.CodedOutputStream
                .compute$capitalized_type$Size(
        ",
        );
        if f.java_type() == JavaType::Bytes {
            p.write("        $number$, ($type$) $oneof_name$_);\n");
        } else {
            p.write("        $number$, ($type$)(($boxed_type$) $oneof_name$_));\n");
        }
        p.write("}\n");
    }

    fn equals_code(&self, f: &FieldInfo, p: &mut Printer) {
        Singular.equals_code(f, p);
    }

    fn hash_code(&self, f: &FieldInfo, p: &mut Printer) {
        Singular.hash_code(f, p);
    }
}

/// A repeated field.
pub struct Repeated;

impl Repeated {
    fn interface_get_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListGetter, Owner::Message);
        p.write("$deprecation$java.util.List<$boxed_type$> get$capitalized_name$List();\n");
    }

    fn interface_get_count_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListCount, Owner::Message);
        p.write("$deprecation$int get$capitalized_name$Count();\n");
    }

    fn interface_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write("$deprecation$$type$ get$capitalized_name$(int index);\n");
    }

    fn get_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListGetter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.util.List<$boxed_type$>
                get$capitalized_name$List() {
              return $name$_;
            }
        ",
        );
    }

    fn get_count_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListCount, Owner::Message);
        p.write(
            r"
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
            $deprecation$public $type$ get$capitalized_name$(int index) {
              return $repeated_get$(index);
            }
        ",
        );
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
            $deprecation$public java.util.List<$boxed_type$>
                get$capitalized_name$List() {
              $name$_.makeImmutable();
              return $name$_;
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
              return $repeated_get$(index);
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
              $repeated_set$(index, value);
              $set_has_field_bit$
              $on_changed$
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
              $repeated_add$(value);
              $set_has_field_bit$
              $on_changed$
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
                java.lang.Iterable<? extends $boxed_type$> values) {
              ensure$capitalized_name$IsMutable(/* capacity= */ -1);
              com.google.protobuf.AbstractMessageLite.Builder.addAll(
                  values, $name$_);
              $set_has_field_bit$
              $on_changed$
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
}

impl FieldTemplates for Repeated {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        self.interface_get_list_method(f, p);
        self.interface_get_count_method(f, p);
        self.interface_get_method(f, p);
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r#"
            @SuppressWarnings("serial")
            private $field_list_type$ $name$_ =
                $empty_list$;
        "#,
        );
        extra_field_info(f, p);
        self.get_list_method(f, p);
        self.get_count_method(f, p);
        self.get_method(f, p);
        if f.field.is_packed() {
            p.write("private int $name$MemoizedSerializedSize = -1;\n");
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

    fn builder_parsing_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            $type$ v = input.read$capitalized_type$();
            ensure$capitalized_name$IsMutable(/* capacity= */ -1);
            $repeated_add$(v);
        ",
        );
    }

    fn builder_parsing_code_from_packed(&self, f: &FieldInfo, p: &mut Printer) {
        if f.fixed_size().is_some() {
            p.write(
                r"
                int length = input.readRawVarint32();
                int limit = input.pushLimit(length);
                int alloc = length > 4096 ? 4096 : length;
                ensure$capitalized_name$IsMutable(alloc / $fixed_size$);
                while (input.getBytesUntilLimit() > 0) {
                  $repeated_add$(input.read$capitalized_type$());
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
                  $repeated_add$(input.read$capitalized_type$());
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
                    output.write$capitalized_type$NoTag($repeated_get$(i));
                  }
                }
            ",
            );
        } else {
            p.write(
                r"
                for (int i = 0; i < $name$_.size(); i++) {
                  output.write$capitalized_type$($number$, $repeated_get$(i));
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
        if f.fixed_size().is_none() {
            p.write(
                r"
                for (int i = 0; i < $name$_.size(); i++) {
                  dataSize += com.google.protobuf.CodedOutputStream
                    .compute$capitalized_type$SizeNoTag($repeated_get$(i));
                }
            ",
            );
        } else {
            p.write("dataSize = $fixed_size$ * $name$_.size();\n");
        }
        p.write("size += dataSize;\n");
        if f.field.is_packed() {
            p.write(
                r"
                size += $tag_size$;
                size += com.google.protobuf.CodedOutputStream
                    .computeInt32SizeNoTag(dataSize);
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
        p.write(
            r"
            if (!get$capitalized_name$List()
                .equals(other.get$capitalized_name$List())) return false;
        ",
        );
    }

    fn hash_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if (get$capitalized_name$Count() > 0) {
              hash = (37 * hash) + $constant_name$;
              hash = (53 * hash) + get$capitalized_name$List().hashCode();
            }
        ",
        );
    }
}
