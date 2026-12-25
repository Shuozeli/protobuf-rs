//! Fields of the type `string`.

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

    fn interface_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write("$deprecation$java.lang.String get$capitalized_name$();\n");
    }

    fn interface_get_bytes_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.bytes_accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            $deprecation$com.google.protobuf.ByteString
                get$capitalized_name$Bytes();
        ",
        );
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
            $deprecation$public java.lang.String get$capitalized_name$() {
              java.lang.Object ref = $name$_;
              if (ref instanceof java.lang.String) {
                return (java.lang.String) ref;
              } else {
                com.google.protobuf.ByteString bs = 
                    (com.google.protobuf.ByteString) ref;
                java.lang.String s = bs.toStringUtf8();
        ",
        );
        if f.checks_utf8() {
            p.write("    $name$_ = s;\n");
        } else {
            p.write(
                r"
                    if (bs.isValidUtf8()) {
                      $name$_ = s;
                    }
            ",
            );
        }
        p.write(
            r"
                return s;
              }
            }
        ",
        );
    }

    fn get_bytes_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.bytes_accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public com.google.protobuf.ByteString
                get$capitalized_name$Bytes() {
              java.lang.Object ref = $name$_;
              if (ref instanceof java.lang.String) {
                com.google.protobuf.ByteString b = 
                    com.google.protobuf.ByteString.copyFromUtf8(
                        (java.lang.String) ref);
                $name$_ = b;
                return b;
              } else {
                return (com.google.protobuf.ByteString) ref;
              }
            }
        ",
        );
    }

    fn builder_has_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.has_presence() {
            f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
            p.write(
                r"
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
            $deprecation$public java.lang.String get$capitalized_name$() {
              java.lang.Object ref = $name$_;
              if (!(ref instanceof java.lang.String)) {
                com.google.protobuf.ByteString bs =
                    (com.google.protobuf.ByteString) ref;
                java.lang.String s = bs.toStringUtf8();
        ",
        );
        if f.checks_utf8() {
            p.write("    $name$_ = s;\n");
        } else {
            p.write(
                r"
                    if (bs.isValidUtf8()) {
                      $name$_ = s;
                    }
            ",
            );
        }
        p.write(
            r"
                return s;
              } else {
                return (java.lang.String) ref;
              }
            }
        ",
        );
    }

    fn builder_get_bytes_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.bytes_accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            $deprecation$public com.google.protobuf.ByteString
                get$capitalized_name$Bytes() {
              java.lang.Object ref = $name$_;
              if (ref instanceof String) {
                com.google.protobuf.ByteString b = 
                    com.google.protobuf.ByteString.copyFromUtf8(
                        (java.lang.String) ref);
                $name$_ = b;
                return b;
              } else {
                return (com.google.protobuf.ByteString) ref;
              }
            }
        ",
        );
    }

    fn builder_set_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Setter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                java.lang.String value) {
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
              $name$_ = getDefaultInstance().get$capitalized_name$();
              $clear_has_field_bit$
              $on_changed$
              return this;
            }
        ",
        );
    }

    fn builder_set_bytes_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.bytes_accessor_doc(p, Accessor::Setter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$Bytes(
                com.google.protobuf.ByteString value) {
              $null_check$
        ",
        );
        if f.checks_utf8() {
            p.write("  checkByteStringIsUtf8(value);\n");
        }
        p.write(
            r"
              $name$_ = value;
              $set_has_field_bit$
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
        self.interface_get_bytes_method(f, p);
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r#"
            @SuppressWarnings("serial")
            private volatile java.lang.Object $name$_ = $default$;
        "#,
        );
        extra_field_info(f, p);
        self.has_method(f, p);
        self.get_method(f, p);
        self.get_bytes_method(f, p);
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("private java.lang.Object $name$_ $default_init$;\n");
        self.builder_has_method(f, p);
        self.builder_get_method(f, p);
        self.builder_get_bytes_method(f, p);
        self.builder_set_method(f, p);
        self.builder_clear_method(f, p);
        self.builder_set_bytes_method(f, p);
    }

    fn initialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = $default$;\n");
    }

    fn builder_clear_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = $default$;\n");
    }

    fn merging_code(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.has_presence() {
            p.write(
                r"
                if (other.has$capitalized_name$()) {
                  $name$_ = other.$name$_;
                  $set_has_field_bit$
                  $on_changed$
                }
            ",
            );
        } else {
            p.write(
                r"
                if (!other.get$capitalized_name$().isEmpty()) {
                  $name$_ = other.$name$_;
                  $set_has_field_bit$
                  $on_changed$
                }
            ",
            );
        }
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
        if f.checks_utf8() {
            p.write(
                r"
                $name$_ = input.readStringRequireUtf8();
                $set_has_field_bit$
            ",
            );
        } else {
            p.write(
                r"
                $name$_ = input.readBytes();
                $set_has_field_bit$
            ",
            );
        }
    }

    fn serialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($is_field_present$) {
              com.google.protobuf.GeneratedMessage.writeString(output, $number$, $name$_);
            }
        ",
        );
    }

    fn serialized_size_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($is_field_present$) {
              size += com.google.protobuf.GeneratedMessage.computeStringSize($number$, $name$_);
            }
        ",
        );
    }

    fn equals_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if (!get$capitalized_name$()
                .equals(other.get$capitalized_name$())) return false;
        ",
        );
    }

    fn hash_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            hash = (37 * hash) + $constant_name$;
            hash = (53 * hash) + get$capitalized_name$().hashCode();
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

    fn get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            $deprecation$public java.lang.String get$capitalized_name$() {
              if ($negated_has_oneof_case_message$) {
                return $default$;
              }
              java.lang.Object ref = $oneof_name$_;
              if (ref instanceof java.lang.String) {
                return (java.lang.String) ref;
              } else {
                com.google.protobuf.ByteString bs = 
                    (com.google.protobuf.ByteString) ref;
                java.lang.String s = bs.toStringUtf8();
        ",
        );
        if f.checks_utf8() {
            p.write("    $oneof_name$_ = s;\n");
        } else {
            p.write(
                r"
                    if (bs.isValidUtf8()) {
                      $oneof_name$_ = s;
                    }
            ",
            );
        }
        p.write(
            r"
                return s;
              }
            }
        ",
        );
    }

    fn get_bytes_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.bytes_accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            $deprecation$public com.google.protobuf.ByteString
                get$capitalized_name$Bytes() {
              if ($negated_has_oneof_case_message$) {
                return com.google.protobuf.ByteString.copyFromUtf8($default$);
              }
              java.lang.Object ref = $oneof_name$_;
              if (ref instanceof java.lang.String) {
                com.google.protobuf.ByteString b = 
                    com.google.protobuf.ByteString.copyFromUtf8(
                        (java.lang.String) ref);
                $oneof_name$_ = b;
                return b;
              } else {
                return (com.google.protobuf.ByteString) ref;
              }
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

    fn builder_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.lang.String get$capitalized_name$() {
              if ($negated_has_oneof_case_message$) {
                return $default$;
              }
              java.lang.Object ref = $oneof_name$_;
              if (!(ref instanceof java.lang.String)) {
                com.google.protobuf.ByteString bs =
                    (com.google.protobuf.ByteString) ref;
                java.lang.String s = bs.toStringUtf8();
        ",
        );
        if f.checks_utf8() {
            p.write("      $oneof_name$_ = s;\n");
        } else {
            p.write(
                r"
                      if (bs.isValidUtf8()) {
                        $oneof_name$_ = s;
                      }
            ",
            );
        }
        p.write(
            r"
                return s;
              } else {
                return (java.lang.String) ref;
              }
            }
        ",
        );
    }

    fn builder_get_bytes_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.bytes_accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public com.google.protobuf.ByteString
                get$capitalized_name$Bytes() {
              if ($negated_has_oneof_case_message$) {
                return com.google.protobuf.ByteString.copyFromUtf8(        $default$);
              }
              java.lang.Object ref = $oneof_name$_;
              if (ref instanceof String) {
                com.google.protobuf.ByteString b = 
                    com.google.protobuf.ByteString.copyFromUtf8(
                        (java.lang.String) ref);
                $oneof_name$_ = b;
                return b;
              } else {
                return (com.google.protobuf.ByteString) ref;
              }
            }
        ",
        );
    }

    fn builder_set_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Setter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                java.lang.String value) {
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

    fn builder_set_bytes_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.bytes_accessor_doc(p, Accessor::Setter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$Bytes(
                com.google.protobuf.ByteString value) {
              $null_check$
        ",
        );
        if f.checks_utf8() {
            p.write("  checkByteStringIsUtf8(value);\n");
        }
        p.write(
            r"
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

    fn builder_parse_method(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private void parse$capitalized_name$(
                com.google.protobuf.CodedInputStream input)
                throws java.io.IOException {
        ",
        );
        p.indent();
        if f.checks_utf8() {
            p.write(
                r"
                switch ($oneof_name$Case_) {
                default:
                  clear$oneof_capitalized_name$HasBits(); // fallthrough
                case 0:
                  $set_oneof_case_message$;
                  $set_has_field_bit$ // fallthrough
                case $number$:
                  break;
                }
                $oneof_name$_ = input.readStringRequireUtf8();
            ",
            );
        } else {
            p.write(
                r"
                com.google.protobuf.ByteString bs = input.readBytes();
                switch ($oneof_name$Case_) {
                default:
                  clear$oneof_capitalized_name$HasBits(); // fallthrough
                case 0:
                  $set_oneof_case_message$;
                  $set_has_field_bit$ // fallthrough
                case $number$:
                  break;
                }
                $oneof_name$_ = bs;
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
        self.get_method(f, p);
        self.get_bytes_method(f, p);
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        self.builder_has_method(f, p);
        self.builder_get_method(f, p);
        self.builder_get_bytes_method(f, p);
        self.builder_set_method(f, p);
        self.builder_clear_method(f, p);
        self.builder_set_bytes_method(f, p);
        self.builder_parse_method(f, p);
    }

    fn merging_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            switch ($oneof_name$Case_) {
            default:
              clear$oneof_capitalized_name$HasBits(); // fallthrough
            case 0:
              $set_oneof_case_message$;
              $set_has_field_bit$ // fallthrough
            case $number$:
              break;
            }
            $oneof_name$_ = other.$oneof_name$_;
            $on_changed$
        ",
        );
    }

    fn builder_parsing_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("parse$capitalized_name$(input);\n");
    }

    fn serialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($has_oneof_case_message$) {
              com.google.protobuf.GeneratedMessage.writeString(output, $number$, $oneof_name$_);
            }
        ",
        );
    }

    fn serialized_size_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($has_oneof_case_message$) {
              size += com.google.protobuf.GeneratedMessage.computeStringSize($number$, $oneof_name$_);
            }
        ",
        );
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
        p.write(
            r"
            $deprecation$java.util.List<java.lang.String>
                get$capitalized_name$List();
        ",
        );
    }

    fn interface_get_count_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListCount, Owner::Message);
        p.write("$deprecation$int get$capitalized_name$Count();\n");
    }

    fn interface_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write("$deprecation$java.lang.String get$capitalized_name$(int index);\n");
    }

    fn interface_get_bytes_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.bytes_accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write(
            r"
            $deprecation$com.google.protobuf.ByteString
                get$capitalized_name$Bytes(int index);
        ",
        );
    }

    fn get_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListGetter, Owner::Message);
        p.write(
            r"
            $deprecation$public com.google.protobuf.ProtocolStringList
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
            $deprecation$public java.lang.String get$capitalized_name$(int index) {
              return $name$_.get(index);
            }
        ",
        );
    }

    fn get_bytes_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.bytes_accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write(
            r"
            $deprecation$public com.google.protobuf.ByteString
                get$capitalized_name$Bytes(int index) {
              return $name$_.getByteString(index);
            }
        ",
        );
    }

    fn ensure_is_mutable_method(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private void ensure$capitalized_name$IsMutable() {
              if (!$name$_.isModifiable()) {
                $name$_ = new com.google.protobuf.LazyStringArrayList($name$_);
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
            $deprecation$public com.google.protobuf.ProtocolStringList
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
            $deprecation$public java.lang.String get$capitalized_name$(int index) {
              return $name$_.get(index);
            }
        ",
        );
    }

    fn builder_get_bytes_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.bytes_accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write(
            r"
            $deprecation$public com.google.protobuf.ByteString
                get$capitalized_name$Bytes(int index) {
              return $name$_.getByteString(index);
            }
        ",
        );
    }

    fn builder_set_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListIndexedSetter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                int index, java.lang.String value) {
              $null_check$
              ensure$capitalized_name$IsMutable();
              $name$_.set(index, value);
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
            $deprecation$public Builder add$capitalized_name$(
                java.lang.String value) {
              $null_check$
              ensure$capitalized_name$IsMutable();
              $name$_.add(value);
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
                java.lang.Iterable<java.lang.String> values) {
              ensure$capitalized_name$IsMutable();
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
              $name$_ =
                $empty_list$;
              $clear_has_field_bit$;
              $on_changed$
              return this;
            }
        ",
        );
    }

    fn builder_add_bytes_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.bytes_accessor_doc(p, Accessor::ListAdder, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder add$capitalized_name$Bytes(
                com.google.protobuf.ByteString value) {
              $null_check$
        ",
        );
        if f.checks_utf8() {
            p.write("  checkByteStringIsUtf8(value);\n");
        }
        p.write(
            r"
              ensure$capitalized_name$IsMutable();
              $name$_.add(value);
              $set_has_field_bit$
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
        self.interface_get_bytes_method(f, p);
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r#"
            @SuppressWarnings("serial")
            private com.google.protobuf.LazyStringArrayList $name$_ =
                $empty_list$;
        "#,
        );
        extra_field_info(f, p);
        self.get_list_method(f, p);
        self.get_count_method(f, p);
        self.get_method(f, p);
        self.get_bytes_method(f, p);
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private com.google.protobuf.LazyStringArrayList $name$_ =
                $empty_list$;
        ",
        );
        self.ensure_is_mutable_method(f, p);
        self.builder_get_list_method(f, p);
        self.builder_get_count_method(f, p);
        self.builder_get_method(f, p);
        self.builder_get_bytes_method(f, p);
        self.builder_set_method(f, p);
        self.builder_add_method(f, p);
        self.builder_add_all_method(f, p);
        self.builder_clear_method(f, p);
        self.builder_add_bytes_method(f, p);
    }

    fn initialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            $name$_ =
                $empty_list$;
        ",
        );
    }

    fn builder_clear_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            $name$_ =
                $empty_list$;
        ",
        );
    }

    fn merging_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if (!other.$name$_.isEmpty()) {
              if ($name$_.isEmpty()) {
                $name$_ = other.$name$_;
                $set_has_field_bit$
              } else {
                ensure$capitalized_name$IsMutable();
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
              $name$_.makeImmutable();
              result.$name$_ = $name$_;
            }
        ",
        );
    }

    fn builder_parsing_code(&self, f: &FieldInfo, p: &mut Printer) {
        if f.checks_utf8() {
            p.write(
                r"
                ensure$capitalized_name$IsMutable();
                $name$_.add(input.readStringRequireUtf8());
            ",
            );
        } else {
            p.write(
                r"
                com.google.protobuf.ByteString bs = input.readBytes();
                ensure$capitalized_name$IsMutable();
                $name$_.add(bs);
            ",
            );
        }
    }

    fn serialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            for (int i = 0; i < $name$_.size(); i++) {
              com.google.protobuf.GeneratedMessage.writeString(output, $number$, $name$_.getRaw(i));
            }
        ",
        );
    }

    fn serialized_size_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            {
              int dataSize = 0;
        ",
        );
        p.indent();
        p.write(
            r"
            for (int i = 0; i < $name$_.size(); i++) {
              dataSize += computeStringSizeNoTag($name$_.getRaw(i));
            }
            size += dataSize;
            size += $tag_size$ * get$capitalized_name$List().size();
        ",
        );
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
