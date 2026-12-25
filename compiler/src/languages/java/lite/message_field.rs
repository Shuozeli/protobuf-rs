//! Fields with messages and groups for the lite runtime.

use super::field::FieldTemplates;
use crate::generator::Printer;
use crate::languages::java::doc_comment::{Accessor, Owner};
use crate::languages::java::field_info::{extra_field_info, FieldInfo};
use crate::languages::java::template::Template;

/// A singular field.
pub struct Singular;

impl FieldTemplates for Singular {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
        p.write("$deprecation$boolean has$capitalized_name$();\n");
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write("$deprecation$$type$ get$capitalized_name$();\n");
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("private $type$ $name$_;\n");
        extra_field_info(f, p);
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public boolean has$capitalized_name$() {
              return $is_field_present_message$;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              return $name$_ == null ? $type$.getDefaultInstance() : $name$_;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            private void set$capitalized_name$($type$ value) {
              java.util.Objects.requireNonNull(value);
              $name$_ = value;
              $set_has_field_bit_message$
            }
        ",
        );
        f.doc(p);
        p.write(
            r#"
            @java.lang.SuppressWarnings("ReferenceEquality")
            private void merge$capitalized_name$($type$ value) {
              java.util.Objects.requireNonNull(value);
              if ($name$_ != null &&
                  $name$_ != $type$.getDefaultInstance()) {
                $name$_ =
                  $type$.newBuilder($name$_).mergeFrom(value).buildPartial();
              } else {
                $name$_ = value;
              }
              $set_has_field_bit_message$
            }
        "#,
        );
        f.doc(p);
        p.write(
            r"
            private void clear$capitalized_name$() {
              $name$_ = null;
              $clear_has_field_bit_message$
            }
        ",
        );
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public boolean has$capitalized_name$() {
              return instance.has$capitalized_name$();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              return instance.get$capitalized_name$();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$($type$ value) {
              copyOnWrite();
              instance.set$capitalized_name$(value);
              return this;
              }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                $type$.Builder builderForValue) {
              copyOnWrite();
              instance.set$capitalized_name$(builderForValue.build());
              return this;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder merge$capitalized_name$($type$ value) {
              copyOnWrite();
              instance.merge$capitalized_name$(value);
              return this;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder clear$capitalized_name$() {  copyOnWrite();
              instance.clear$capitalized_name$();
              return this;
            }
        ",
        );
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
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public boolean has$capitalized_name$() {
              return $has_oneof_case_message$;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              if ($has_oneof_case_message$) {
                 return ($type$) $oneof_name$_;
              }
              return $type$.getDefaultInstance();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            private void set$capitalized_name$($type$ value) {
              java.util.Objects.requireNonNull(value);
              $oneof_name$_ = value;
              $set_oneof_case_message$;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            private void merge$capitalized_name$($type$ value) {
              java.util.Objects.requireNonNull(value);
              if ($has_oneof_case_message$ &&
                  $oneof_name$_ != $type$.getDefaultInstance()) {
                $oneof_name$_ = $type$.newBuilder(($type$) $oneof_name$_)
                    .mergeFrom(value).buildPartial();
              } else {
                $oneof_name$_ = value;
              }
              $set_oneof_case_message$;
            }
        ",
        );
        f.doc(p);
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
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public boolean has$capitalized_name$() {
              return instance.has$capitalized_name$();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              return instance.get$capitalized_name$();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$($type$ value) {
              copyOnWrite();
              instance.set$capitalized_name$(value);
              return this;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                $type$.Builder builderForValue) {
              copyOnWrite();
              instance.set$capitalized_name$(builderForValue.build());
              return this;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder merge$capitalized_name$($type$ value) {
              copyOnWrite();
              instance.merge$capitalized_name$(value);
              return this;
            }
        ",
        );
        f.doc(p);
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
}

/// A repeated field.
pub struct Repeated;

impl FieldTemplates for Repeated {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$java.util.List<$type$> 
                get$capitalized_name$List();
        ",
        );
        f.doc(p);
        p.write("$deprecation$$type$ get$capitalized_name$(int index);\n");
        f.doc(p);
        p.write("$deprecation$int get$capitalized_name$Count();\n");
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("private com.google.protobuf.Internal.ProtobufList<$type$> $name$_;\n");
        extra_field_info(f, p);
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.util.List<$type$> get$capitalized_name$List() {
              return $name$_;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public java.util.List<? extends $type$OrBuilder> 
                get$capitalized_name$OrBuilderList() {
              return $name$_;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public int get$capitalized_name$Count() {
              return $name$_.size();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$(int index) {
              return $name$_.get(index);
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public $type$OrBuilder get$capitalized_name$OrBuilder(
                int index) {
              return $name$_.get(index);
            }
            private void ensure$capitalized_name$IsMutable() {
              com.google.protobuf.Internal.ProtobufList<$type$> tmp = $name$_;
              if (!tmp.isModifiable()) {
                $name$_ =
                    com.google.protobuf.GeneratedMessageLite.mutableCopy(tmp);
               }
            }

        ",
        );
        f.doc(p);
        p.write(
            r"
            private void set$capitalized_name$(
                int index, $type$ value) {
              java.util.Objects.requireNonNull(value);
              ensure$capitalized_name$IsMutable();
              $name$_.set(index, value);
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            private void add$capitalized_name$($type$ value) {
              java.util.Objects.requireNonNull(value);
              ensure$capitalized_name$IsMutable();
              $name$_.add(value);
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            private void add$capitalized_name$(
                int index, $type$ value) {
              java.util.Objects.requireNonNull(value);
              ensure$capitalized_name$IsMutable();
              $name$_.add(index, value);
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            private void addAll$capitalized_name$(
                java.lang.Iterable<? extends $type$> values) {
              ensure$capitalized_name$IsMutable();
              com.google.protobuf.AbstractMessageLite.addAll(
                  values, $name$_);
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            private void clear$capitalized_name$() {
              $name$_ = emptyProtobufList();
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            private void remove$capitalized_name$(int index) {
              ensure$capitalized_name$IsMutable();
              $name$_.remove(index);
            }
        ",
        );
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.util.List<$type$> get$capitalized_name$List() {
              return java.util.Collections.unmodifiableList(
                  instance.get$capitalized_name$List());
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public int get$capitalized_name$Count() {
              return instance.get$capitalized_name$Count();
        ",
        );
        p.write("}");
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$(int index) {
              return instance.get$capitalized_name$(index);
            }
        ",
        );
        f.doc(p);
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
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                int index, $type$.Builder builderForValue) {
              copyOnWrite();
              instance.set$capitalized_name$(index,
                  builderForValue.build());
              return this;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder add$capitalized_name$($type$ value) {
              copyOnWrite();
              instance.add$capitalized_name$(value);
              return this;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder add$capitalized_name$(
                int index, $type$ value) {
              copyOnWrite();
              instance.add$capitalized_name$(index, value);
              return this;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder add$capitalized_name$(
                $type$.Builder builderForValue) {
              copyOnWrite();
              instance.add$capitalized_name$(builderForValue.build());
              return this;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder add$capitalized_name$(
                int index, $type$.Builder builderForValue) {
              copyOnWrite();
              instance.add$capitalized_name$(index,
                  builderForValue.build());
              return this;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder addAll$capitalized_name$(
                java.lang.Iterable<? extends $type$> values) {
              copyOnWrite();
              instance.addAll$capitalized_name$(values);
              return this;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder clear$capitalized_name$() {
              copyOnWrite();
              instance.clear$capitalized_name$();
              return this;
            }
        ",
        );
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder remove$capitalized_name$(int index) {
              copyOnWrite();
              instance.remove$capitalized_name$(index);
              return this;
            }
        ",
        );
    }

    fn initialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = emptyProtobufList();\n");
    }
}
