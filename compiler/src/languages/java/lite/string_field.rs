//! Fields of the type `string` for the lite runtime.

use super::field::FieldTemplates;
use crate::generator::Printer;
use crate::languages::java::doc_comment::{Accessor, Owner};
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
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write("$deprecation$java.lang.String get$capitalized_name$();\n");
        f.bytes_accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            $deprecation$com.google.protobuf.ByteString
                get$capitalized_name$Bytes();
        ",
        );
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("private java.lang.String $name$_;\n");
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
            $deprecation$public java.lang.String get$capitalized_name$() {
              return $name$_;
            }
        ",
        );
        f.bytes_accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public com.google.protobuf.ByteString
                get$capitalized_name$Bytes() {
              return com.google.protobuf.ByteString.copyFromUtf8($name$_);
            }
        ",
        );
        f.accessor_doc(p, Accessor::Setter, Owner::Private);
        p.write(
            r"
            private void set$capitalized_name$(
                java.lang.String value) {
              java.util.Objects.requireNonNull(value);
              $set_has_field_bit_message$
              $name$_ = value;
            }
        ",
        );
        f.accessor_doc(p, Accessor::Clearer, Owner::Private);
        p.write(
            r"
            private void clear$capitalized_name$() {
              $clear_has_field_bit_message$
              $name$_ = getDefaultInstance().get$capitalized_name$();
            }
        ",
        );
        f.bytes_accessor_doc(p, Accessor::Setter, Owner::Private);
        p.write(
            r"
            private void set$capitalized_name$Bytes(
                com.google.protobuf.ByteString value) {
        ",
        );
        if f.checks_utf8() {
            p.write("  checkByteStringIsUtf8(value);\n");
        }
        p.write(
            r"
              $name$_ = value.toStringUtf8();
              $set_has_field_bit_message$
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
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.lang.String get$capitalized_name$() {
              return instance.get$capitalized_name$();
            }
        ",
        );
        f.bytes_accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public com.google.protobuf.ByteString
                get$capitalized_name$Bytes() {
              return instance.get$capitalized_name$Bytes();
            }
        ",
        );
        f.accessor_doc(p, Accessor::Setter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                java.lang.String value) {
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
        f.bytes_accessor_doc(p, Accessor::Setter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$Bytes(
                com.google.protobuf.ByteString value) {
              copyOnWrite();
              instance.set$capitalized_name$Bytes(value);
              return this;
            }
        ",
        );
    }

    fn initialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = $default$;\n");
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
            $deprecation$public java.lang.String get$capitalized_name$() {
              java.lang.String ref $default_init$;
              if ($has_oneof_case_message$) {
                ref = (java.lang.String) $oneof_name$_;
              }
              return ref;
            }
        ",
        );
        f.bytes_accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public com.google.protobuf.ByteString
                get$capitalized_name$Bytes() {
              java.lang.String ref $default_init$;
              if ($has_oneof_case_message$) {
                ref = (java.lang.String) $oneof_name$_;
              }
              return com.google.protobuf.ByteString.copyFromUtf8(ref);
            }
        ",
        );
        f.accessor_doc(p, Accessor::Setter, Owner::Private);
        p.write(
            r"
            private void set$capitalized_name$(
                java.lang.String value) {
              java.util.Objects.requireNonNull(value);
              $set_oneof_case_message$;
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
        f.bytes_accessor_doc(p, Accessor::Setter, Owner::Private);
        p.write(
            r"
            private void set$capitalized_name$Bytes(
                com.google.protobuf.ByteString value) {
        ",
        );
        if f.checks_utf8() {
            p.write("  checkByteStringIsUtf8(value);\n");
        }
        p.write(
            r"
              $oneof_name$_ = value.toStringUtf8();
              $set_oneof_case_message$;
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
            $deprecation$public java.lang.String get$capitalized_name$() {
              return instance.get$capitalized_name$();
            }
        ",
        );
        f.bytes_accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public com.google.protobuf.ByteString
                get$capitalized_name$Bytes() {
              return instance.get$capitalized_name$Bytes();
            }
        ",
        );
        f.accessor_doc(p, Accessor::Setter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                java.lang.String value) {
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
        f.bytes_accessor_doc(p, Accessor::Setter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$Bytes(
                com.google.protobuf.ByteString value) {
              copyOnWrite();
              instance.set$capitalized_name$Bytes(value);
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
        p.write(
            r"
            $deprecation$java.util.List<java.lang.String>
                get$capitalized_name$List();
        ",
        );
        f.accessor_doc(p, Accessor::ListCount, Owner::Message);
        p.write("$deprecation$int get$capitalized_name$Count();\n");
        f.accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write("$deprecation$java.lang.String get$capitalized_name$(int index);\n");
        f.accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write(
            r"
            $deprecation$com.google.protobuf.ByteString
                get$capitalized_name$Bytes(int index);
        ",
        );
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("private com.google.protobuf.Internal.ProtobufList<java.lang.String> $name$_;\n");
        extra_field_info(f, p);
        f.accessor_doc(p, Accessor::ListGetter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.util.List<java.lang.String> get$capitalized_name$List() {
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
            $deprecation$public java.lang.String get$capitalized_name$(int index) {
              return $name$_.get(index);
            }
        ",
        );
        f.bytes_accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public com.google.protobuf.ByteString
                get$capitalized_name$Bytes(int index) {
              return com.google.protobuf.ByteString.copyFromUtf8(
                  $name$_.get(index));
            }
            private void ensure$capitalized_name$IsMutable() {
              com.google.protobuf.Internal.ProtobufList<java.lang.String> tmp =
                  $name$_;  if (!tmp.isModifiable()) {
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
                int index, java.lang.String value) {
              java.util.Objects.requireNonNull(value);
              ensure$capitalized_name$IsMutable();
              $name$_.set(index, value);
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListAdder, Owner::Private);
        p.write(
            r"
            private void add$capitalized_name$(
                java.lang.String value) {
              java.util.Objects.requireNonNull(value);
              ensure$capitalized_name$IsMutable();
              $name$_.add(value);
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListMultiAdder, Owner::Private);
        p.write(
            r"
            private void addAll$capitalized_name$(
                java.lang.Iterable<java.lang.String> values) {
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
        f.bytes_accessor_doc(p, Accessor::ListAdder, Owner::Private);
        p.write(
            r"
            private void add$capitalized_name$Bytes(
                com.google.protobuf.ByteString value) {
        ",
        );
        if f.checks_utf8() {
            p.write("  checkByteStringIsUtf8(value);\n");
        }
        p.write(
            r"
              ensure$capitalized_name$IsMutable();
              $name$_.add(value.toStringUtf8());
            }
        ",
        );
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::ListGetter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.util.List<java.lang.String>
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
            $deprecation$public java.lang.String get$capitalized_name$(int index) {
              return instance.get$capitalized_name$(index);
            }
        ",
        );
        f.bytes_accessor_doc(p, Accessor::ListIndexedGetter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public com.google.protobuf.ByteString
                get$capitalized_name$Bytes(int index) {
              return instance.get$capitalized_name$Bytes(index);
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListIndexedSetter, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                int index, java.lang.String value) {
              copyOnWrite();
              instance.set$capitalized_name$(index, value);
              return this;
            }
        ",
        );
        f.accessor_doc(p, Accessor::ListAdder, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder add$capitalized_name$(
                java.lang.String value) {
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
                java.lang.Iterable<java.lang.String> values) {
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
        f.bytes_accessor_doc(p, Accessor::ListAdder, Owner::Builder);
        p.write(
            r"
            $deprecation$public Builder add$capitalized_name$Bytes(
                com.google.protobuf.ByteString value) {
              copyOnWrite();
              instance.add$capitalized_name$Bytes(value);
              return this;
            }
        ",
        );
    }

    fn initialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = $empty_list$;\n");
    }
}
