//! Fields with numbers, bools and `bytes` for the lite runtime.

use super::field::FieldTemplates;
use crate::generator::Printer;
use crate::languages::java::doc_comment::{Accessor, Owner};
use crate::languages::java::field_info::{extra_field_info, FieldInfo};
use crate::languages::java::java_type::JavaType;
use crate::languages::java::template::Template;

/// A singular field.
pub struct Singular;

impl FieldTemplates for Singular {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.has_presence() {
            f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
            p.write("$deprecation$boolean has$capitalized_name$();\n");
        }
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write("$deprecation$$type$ get$capitalized_name$();\n");
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        if f.has_custom_bytes_default() {
            p.write("private static final $field_type$ $bytes_default$ = $default$;\n");
        }
        p.write("private $field_type$ $name$_;\n");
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
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              return $name$_;
            }
        ",
        );
        f.accessor_doc(p, Accessor::Setter, Owner::Private);
        p.write(
            r"
            private void set$capitalized_name$($type$ value) {
            $null_check$  $set_has_field_bit_message$
              $name$_ = value;
            }
        ",
        );
        f.accessor_doc(p, Accessor::Clearer, Owner::Private);
        p.write(
            r"
            private void clear$capitalized_name$() {
              $clear_has_field_bit_message$
        ",
        );
        let java_type = f.java_type();
        if java_type == JavaType::String || java_type == JavaType::Bytes {
            p.write("  $name$_ = getDefaultInstance().get$capitalized_name$();\n");
        } else {
            p.write("  $name$_ = $default$;\n");
        }
        p.write("}\n");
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
        if f.has_custom_bytes_default() {
            p.write("$name$_ = $bytes_default$;\n");
        } else if !f.has_java_default() {
            p.write("$name$_ = $default$;\n");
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
        f.accessor_doc(p, Accessor::Setter, Owner::Private);
        p.write(
            r"
            private void set$capitalized_name$($type$ value) {
            $null_check$  $set_oneof_case_message$;
              $oneof_name$_ = value;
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
        p.write("$deprecation$java.util.List<$boxed_type$> get$capitalized_name$List();\n");
        f.accessor_doc(p, Accessor::ListCount, Owner::Message);
        p.write("$deprecation$int get$capitalized_name$Count();\n");
        f.accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write("$deprecation$$type$ get$capitalized_name$(int index);\n");
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("private $field_list_type$ $name$_;\n");
        extra_field_info(f, p);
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
              return $repeated_get$(index);
            }
        ",
        );
        if f.field.is_packed() && f.context.has_generated_methods() {
            p.write("private int $name$MemoizedSerializedSize = -1;\n");
        }
        p.write(
            r"
            private void ensure$capitalized_name$IsMutable() {
              $field_list_type$ tmp = $name$_;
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
            $null_check$  ensure$capitalized_name$IsMutable();
              $repeated_set$(index, value);
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListAdder, Owner::Private);
        p.write(
            r"
            private void add$capitalized_name$($type$ value) {
            $null_check$  ensure$capitalized_name$IsMutable();
              $repeated_add$(value);
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListMultiAdder, Owner::Private);
        p.write(
            r"
            private void addAll$capitalized_name$(
                java.lang.Iterable<? extends $boxed_type$> values) {
              ensure$capitalized_name$IsMutable();
              com.google.protobuf.AbstractMessageLite.addAll(
                  values, $name$_);
            }
        ",
        );
        f.accessor_doc(p, Accessor::Clearer, Owner::Private);
        p.write(
            r"
            private void clear$capitalized_name$() {
              $name$_ = $empty_list$;
            }
        ",
        );
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListGetter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.util.List<$boxed_type$>
                get$capitalized_name$List() {
              return java.util.Collections.unmodifiableList(
                  instance.get$capitalized_name$List());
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
        f.accessor_doc(p, Accessor::Setter, Owner::Builder);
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
                java.lang.Iterable<? extends $boxed_type$> values) {
              copyOnWrite();
              instance.addAll$capitalized_name$(values);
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

    fn initialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = $empty_list$;\n");
    }
}
