//! Fields with messages and groups.

use super::field::FieldTemplates;
use crate::generator::Printer;
use crate::languages::java::doc_comment::{Accessor, Owner};
use crate::languages::java::field_info::{extra_field_info, FieldInfo};
use crate::languages::java::template::Template;
use crate::schema::FieldType;

/// Writes different code for a field with and without a nested builder.
fn nested_builder_condition(p: &mut Printer, regular: &str, nested: &str) {
    p.write("if ($name$Builder_ == null) {\n");
    p.with_indent(|p| p.write(regular));
    p.write("} else {\n");
    p.with_indent(|p| p.write(nested));
    p.write("}\n");
}

/// Writes a method that starts with [`nested_builder_condition`].
fn nested_builder_function(
    p: &mut Printer,
    prototype: &str,
    regular: &str,
    nested: &str,
    trailing: &str,
) {
    p.write(prototype);
    p.write(" {\n");
    p.with_indent(|p| {
        nested_builder_condition(p, regular, nested);
        p.write(trailing);
    });
    p.write("}\n");
}

/// A singular field.
pub struct Singular;

impl Singular {
    fn interface_has_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
        p.write("$deprecation$boolean has$capitalized_name$();\n");
    }

    fn interface_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write("$deprecation$$type$ get$capitalized_name$();\n");
    }

    fn interface_get_or_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write("$deprecation$$type$OrBuilder get$capitalized_name$OrBuilder();\n");
    }

    fn has_method(&self, f: &FieldInfo, p: &mut Printer) {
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

    fn get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$() {
              return $name$_ == null ? $type$.getDefaultInstance() : $name$_;
            }
        ",
        );
    }

    fn get_or_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$OrBuilder get$capitalized_name$OrBuilder() {
              return $name$_ == null ? $type$.getDefaultInstance() : $name$_;
            }
        ",
        );
    }

    fn write_field_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.kind() == FieldType::Group {
            p.write(
                r"
                private void write$capitalized_name$Field(
                    com.google.protobuf.CodedOutputStream output)
                    throws java.io.IOException {
                  output.writeGroup($number$, get$capitalized_name$());
                }
            ",
            );
        } else {
            p.write(
                r"
                private void write$capitalized_name$Field(
                    com.google.protobuf.CodedOutputStream output)
                    throws java.io.IOException {
                  $type$ tmp = get$capitalized_name$();
                  output.writeUInt32NoTag($tag$);
                  output.writeUInt32NoTag(tmp.getSerializedSize());
                  tmp.writeTo(output);
                }
            ",
            );
        }
    }

    fn builder_has_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Hazzer, Owner::Message);
        p.write(
            r"
            $deprecation$public boolean has$capitalized_name$() {
              return $get_has_field_bit$;
            }
        ",
        );
    }

    fn builder_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.accessor_doc(p, Accessor::Getter, Owner::Message);
        nested_builder_function(
            p,
            "$deprecation$public $type$ get$capitalized_name$()",
            "return $name$_ == null ? $type$.getDefaultInstance() : $name$_;\n",
            "return $name$Builder_.getMessage();\n",
            "",
        );
    }

    fn builder_set_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public Builder set$capitalized_name$($type$ value)",
            r"
                java.util.Objects.requireNonNull(value);
                $name$_ = value;
            ",
            "$name$Builder_.setMessage(value);\n",
            r"
                $set_has_field_bit$
                $on_changed$
                return this;
            ",
        );
    }

    fn builder_set_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                $type$.Builder builderForValue) {
              java.util.Objects.requireNonNull(builderForValue);
              return set$capitalized_name$(builderForValue.build());
            }
        ",
        );
    }

    fn builder_merge_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public Builder merge$capitalized_name$($type$ value)",
            r"
                if ($get_has_field_bit$ &&
                  $name$_ != null &&
                  $name$_ != $type$.getDefaultInstance()) {
                  get$capitalized_name$Builder().mergeFrom(value);
                } else {
                  $name$_ = value;
                }
            ",
            "$name$Builder_.mergeFrom(value);\n",
            r"
                if ($name$_ != null) {
                  $set_has_field_bit$
                  $on_changed$
                }
                return this;
            ",
        );
    }

    fn builder_clear_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder clear$capitalized_name$() {
              $clear_has_field_bit$
              $name$_ = null;
              if ($name$Builder_ != null) {
                $name$Builder_.dispose();
                $name$Builder_ = null;
              }
              $on_changed$
              return this;
            }
        ",
        );
    }

    fn builder_get_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public $type$.Builder get$capitalized_name$Builder() {
              $set_has_field_bit$
              $on_changed$
              return internalGet$capitalized_name$FieldBuilder().getBuilder();
            }
        ",
        );
    }

    fn builder_get_or_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public $type$OrBuilder get$capitalized_name$OrBuilder() {
              if ($name$Builder_ != null) {
                return $name$Builder_.getMessageOrBuilder();
              } else {
                return $name$_ == null ?
                    $type$.getDefaultInstance() : $name$_;
              }
            }
        ",
        );
    }

    fn builder_internal_get_field_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            private com.google.protobuf.SingleFieldBuilder<
                $type$, $type$.Builder, $type$OrBuilder> 
                internalGet$capitalized_name$FieldBuilder() {
              if ($name$Builder_ == null) {
                $name$Builder_ = new com.google.protobuf.SingleFieldBuilder<
                    $type$, $type$.Builder, $type$OrBuilder>(
                        get$capitalized_name$(),
                        getParentForChildren(),
                        isClean());
                $name$_ = null;
              }
              $set_has_field_bit$
              return $name$Builder_;
            }
        ",
        );
    }

    fn builder_parse_method(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private void parse$capitalized_name$Field(
                com.google.protobuf.CodedInputStream input,
                com.google.protobuf.ExtensionRegistryLite extensionRegistry)
                throws java.io.IOException {
        ",
        );
        p.indent();
        if f.field.kind() == FieldType::Group {
            p.write(
                r"
                if ($name$_ != null || $name$Builder_ != null) {
                  input.readGroup($number$,
                      internalGet$capitalized_name$FieldBuilder().getBuilder(),
                      extensionRegistry);
                } else {
                  $name$_ = input.readGroup($number$, $type$.parser(),
                      extensionRegistry);
                }
                $set_has_field_bit$
            ",
            );
        } else {
            p.write(
                r"
                final int oldLimit = input.pushLimitBeforeMessage();
                if ($name$_ != null || $name$Builder_ != null) {
                  internalGet$capitalized_name$FieldBuilder().getBuilder()
                      .mergeFrom(input, extensionRegistry);
                } else {
                  $name$_ = $type$.parser().parsePartialFrom(input, extensionRegistry);
                }
                input.popLimitAfterMessage(oldLimit);
                $set_has_field_bit$
            ",
            );
        }
        p.outdent();
        p.write("}\n");
    }
}

impl FieldTemplates for Singular {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        self.interface_has_method(f, p);
        self.interface_get_method(f, p);
        self.interface_get_or_builder_method(f, p);
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write("private $type$ $name$_;\n");
        extra_field_info(f, p);
        self.has_method(f, p);
        self.get_method(f, p);
        self.get_or_builder_method(f, p);
        self.write_field_method(f, p);
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private $type$ $name$_;
            private com.google.protobuf.SingleFieldBuilder<
                $type$, $type$.Builder, $type$OrBuilder> $name$Builder_;
        ",
        );
        self.builder_has_method(f, p);
        self.builder_get_method(f, p);
        self.builder_set_method(f, p);
        self.builder_set_builder_method(f, p);
        self.builder_merge_method(f, p);
        self.builder_clear_method(f, p);
        self.builder_get_builder_method(f, p);
        self.builder_get_or_builder_method(f, p);
        self.builder_internal_get_field_builder_method(f, p);
        self.builder_parse_method(f, p);
    }

    fn builder_clear_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            $name$_ = null;
            if ($name$Builder_ != null) {
              $name$Builder_.dispose();
              $name$Builder_ = null;
            }
        ",
        );
    }

    fn merging_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if (other.has$capitalized_name$()) {
              merge$capitalized_name$(other.get$capitalized_name$());
            }
        ",
        );
    }

    fn building_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($get_has_field_bit_from_local$) {
              result.$name$_ = $name$Builder_ == null
                  ? $name$_
                  : $name$Builder_.build();
              $set_has_field_bit_to_local$;
            }
        ",
        );
    }

    fn builder_parsing_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("parse$capitalized_name$Field(input, extensionRegistry);\n");
    }

    fn serialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($is_field_present$) {
              write$capitalized_name$Field(output);
            }
        ",
        );
    }

    fn serialized_size_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($is_field_present$) {
              size += com.google.protobuf.CodedOutputStream
                .compute$group_or_message$Size($number$, get$capitalized_name$());
            }
        ",
        );
    }

    fn field_builder_initialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("internalGet$capitalized_name$FieldBuilder();\n");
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
                 return ($type$) $oneof_name$_;
              }
              return $type$.getDefaultInstance();
            }
        ",
        );
    }

    fn get_or_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$OrBuilder get$capitalized_name$OrBuilder() {
              if ($has_oneof_case_message$) {
                 return ($type$) $oneof_name$_;
              }
              return $type$.getDefaultInstance();
            }
        ",
        );
    }

    fn write_field_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.kind() == FieldType::Group {
            p.write(
                r"
                private void write$capitalized_name$Field(
                    com.google.protobuf.CodedOutputStream output)
                    throws java.io.IOException {
                  output.writeGroup($number$, ($type$) $oneof_name$_);
                }
            ",
            );
        } else {
            p.write(
                r"
                private void write$capitalized_name$Field(
                    com.google.protobuf.CodedOutputStream output)
                    throws java.io.IOException {
                  $type$ tmp = ($type$) $oneof_name$_;
                  output.writeUInt32NoTag($tag$);
                  output.writeUInt32NoTag(tmp.getSerializedSize());
                  tmp.writeTo(output);
                }
            ",
            );
        }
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
        nested_builder_function(
            p,
            "@java.lang.Override\n$deprecation$public $type$ get$capitalized_name$()",
            r"
                if ($has_oneof_case_message$) {
                  return ($type$) $oneof_name$_;
                }
                return $type$.getDefaultInstance();
            ",
            r"
                if ($has_oneof_case_message$) {
                  return $name$Builder_.getMessage();
                }
                return $type$.getDefaultInstance();
            ",
            "",
        );
    }

    fn builder_set_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public Builder set$capitalized_name$($type$ value)",
            r"
                java.util.Objects.requireNonNull(value);
                $oneof_name$_ = value;
                $on_changed$
            ",
            "$name$Builder_.setMessage(value);\n",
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
                return this;
            ",
        );
    }

    fn builder_set_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                $type$.Builder builderForValue) {
              java.util.Objects.requireNonNull(builderForValue);
              return set$capitalized_name$(builderForValue.build());
            }
        ",
        );
    }

    fn builder_merge_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public Builder merge$capitalized_name$($type$ value)",
            r"
                if ($has_oneof_case_message$ &&
                    $oneof_name$_ != $type$.getDefaultInstance()) {
                  $oneof_name$_ = $type$.newBuilder(($type$) $oneof_name$_)
                      .mergeFrom(value).buildPartial();
                } else {
                  $oneof_name$_ = value;
                }
                $on_changed$
            ",
            r"
                if ($has_oneof_case_message$) {
                  $name$Builder_.mergeFrom(value);
                } else {
                  $name$Builder_.setMessage(value);
                }
            ",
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
                return this;
            ",
        );
    }

    fn builder_clear_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public Builder clear$capitalized_name$()",
            r"
                if ($has_oneof_case_message$) {
                  $clear_oneof_case_message$;
                  $clear_has_field_bit$
                  $oneof_name$_ = null;
                  $on_changed$
                }
            ",
            r"
                if ($has_oneof_case_message$) {
                  $clear_oneof_case_message$;
                  $clear_has_field_bit$
                  $oneof_name$_ = null;
                }
                $name$Builder_.clear();
            ",
            "return this;\n",
        );
    }

    fn builder_get_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public $type$.Builder get$capitalized_name$Builder() {
              return internalGet$capitalized_name$FieldBuilder().getBuilder();
            }
        ",
        );
    }

    fn builder_get_or_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$OrBuilder get$capitalized_name$OrBuilder() {
              if (($has_oneof_case_message$) && ($name$Builder_ != null)) {
                return $name$Builder_.getMessageOrBuilder();
              } else {
                if ($has_oneof_case_message$) {
                  return ($type$) $oneof_name$_;
                }
                return $type$.getDefaultInstance();
              }
            }
        ",
        );
    }

    fn builder_internal_get_field_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            private com.google.protobuf.SingleFieldBuilder<
                $type$, $type$.Builder, $type$OrBuilder> 
                internalGet$capitalized_name$FieldBuilder() {
              if ($name$Builder_ == null) {
                if (!($has_oneof_case_message$)) {
                  $oneof_name$_ = $type$.getDefaultInstance();
                }
                $name$Builder_ = new com.google.protobuf.SingleFieldBuilder<
                    $type$, $type$.Builder, $type$OrBuilder>(
                        ($type$) $oneof_name$_,
                        getParentForChildren(),
                        isClean());
                $oneof_name$_ = null;
              }
              switch ($oneof_name$Case_) {
              default:
                clear$oneof_capitalized_name$HasBits(); // fallthrough
              case 0:
                $set_oneof_case_message$;
                $set_has_field_bit$ // fallthrough
              case $number$:
                break;
              }
              $on_changed$
              return $name$Builder_;
            }
        ",
        );
    }

    fn builder_parse_method(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private void parse$capitalized_name$(
                com.google.protobuf.CodedInputStream input,
                com.google.protobuf.ExtensionRegistryLite extensionRegistry)
                throws java.io.IOException {
        ",
        );
        p.indent();
        if f.field.kind() == FieldType::Group {
            p.write(
                r"
                input.readGroup($number$,
                    internalGet$capitalized_name$FieldBuilder().getBuilder(),
                    extensionRegistry);
                switch ($oneof_name$Case_) {
                default:
                  clear$oneof_capitalized_name$HasBits(); // fallthrough
                case 0:
                  $set_oneof_case_message$;
                  $set_has_field_bit$ // fallthrough
                case $number$:
                  break;
                }
            ",
            );
        } else {
            p.write(
                r"
                input.readMessage(
                    internalGet$capitalized_name$FieldBuilder().getBuilder(),
                    extensionRegistry);
                switch ($oneof_name$Case_) {
                default:
                  clear$oneof_capitalized_name$HasBits(); // fallthrough
                case 0:
                  $set_oneof_case_message$;
                  $set_has_field_bit$ // fallthrough
                case $number$:
                  break;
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
        self.get_method(f, p);
        self.get_or_builder_method(f, p);
        self.write_field_method(f, p);
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private com.google.protobuf.SingleFieldBuilder<
                $type$, $type$.Builder, $type$OrBuilder> $name$Builder_;
        ",
        );
        self.builder_has_method(f, p);
        self.builder_get_method(f, p);
        self.builder_set_method(f, p);
        self.builder_set_builder_method(f, p);
        self.builder_merge_method(f, p);
        self.builder_clear_method(f, p);
        self.builder_get_builder_method(f, p);
        self.builder_get_or_builder_method(f, p);
        self.builder_internal_get_field_builder_method(f, p);
        self.builder_parse_method(f, p);
    }

    fn builder_clear_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($name$Builder_ != null) {
              $name$Builder_.clear();
            }
        ",
        );
    }

    fn merging_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("merge$capitalized_name$(other.get$capitalized_name$());\n");
    }

    fn building_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($get_has_field_bit_from_local$) {
              result.$oneof_name$_ = $name$Builder_ == null
                  ? $oneof_name$_
                  : $name$Builder_.build();
              result.$oneof_name$Case_ = $number$;
              $set_has_field_bit_to_local$;
            }
        ",
        );
    }

    fn builder_parsing_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("parse$capitalized_name$(input, extensionRegistry);\n");
    }

    fn serialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($has_oneof_case_message$) {
              write$capitalized_name$Field(output);
            }
        ",
        );
    }

    fn serialized_size_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            if ($has_oneof_case_message$) {
              size += com.google.protobuf.CodedOutputStream
                .compute$group_or_message$Size($number$, ($type$) $oneof_name$_);
            }
        ",
        );
    }

    fn field_builder_initialization_code(&self, f: &FieldInfo, p: &mut Printer) {
        Singular.field_builder_initialization_code(f, p);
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
        f.doc(p);
        p.write(
            r"
            $deprecation$java.util.List<$type$> 
                get$capitalized_name$List();
        ",
        );
    }

    fn interface_get_count_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write("$deprecation$int get$capitalized_name$Count();\n");
    }

    fn interface_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write("$deprecation$$type$ get$capitalized_name$(int index);\n");
    }

    fn interface_get_or_builder_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$java.util.List<? extends $type$OrBuilder> 
                get$capitalized_name$OrBuilderList();
        ",
        );
    }

    fn interface_get_or_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$$type$OrBuilder get$capitalized_name$OrBuilder(
                int index);
        ",
        );
    }

    fn get_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.util.List<$type$> get$capitalized_name$List() {
              return $name$_;
            }
        ",
        );
    }

    fn get_or_builder_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public java.util.List<? extends $type$OrBuilder> 
                get$capitalized_name$OrBuilderList() {
              return $name$_;
            }
        ",
        );
    }

    fn get_count_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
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
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$ get$capitalized_name$(int index) {
              return $name$_.get(index);
            }
        ",
        );
    }

    fn get_or_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            @java.lang.Override
            $deprecation$public $type$OrBuilder get$capitalized_name$OrBuilder(
                int index) {
              return $name$_.get(index);
            }
        ",
        );
    }

    fn write_field_method(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.kind() == FieldType::Group {
            p.write(
                r"
                private void write$capitalized_name$Field(
                    com.google.protobuf.CodedOutputStream output)
                    throws java.io.IOException {
                  for (int i = 0; i < $name$_.size(); i++) {
                    output.writeGroup($number$, $name$_.get(i));
                  }
                }
            ",
            );
        } else {
            p.write(
                r"
                private void write$capitalized_name$Field(
                    com.google.protobuf.CodedOutputStream output)
                    throws java.io.IOException {
                  for (int i = 0; i < $name$_.size(); i++) {
                    $type$ tmp = $name$_.get(i);
                    output.writeUInt32NoTag($tag$);
                    output.writeUInt32NoTag(tmp.getSerializedSize());
                    tmp.writeTo(output);
                  }
                }
            ",
            );
        }
    }

    fn ensure_is_mutable_method(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private void ensure$capitalized_name$IsMutable() {
              if (!$name$_.isModifiable()) {
                $name$_ = makeMutableCopy($name$_);
              }
              $set_has_field_bit$
            }
        ",
        );
    }

    fn builder_get_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public java.util.List<$type$> get$capitalized_name$List()",
            r"
                $name$_.makeImmutable();
                return $name$_;
            ",
            "return $name$Builder_.getMessageList();\n",
            "",
        );
    }

    fn builder_get_count_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public int get$capitalized_name$Count()",
            "return $name$_.size();\n",
            "return $name$Builder_.getCount();\n",
            "",
        );
    }

    fn builder_get_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public $type$ get$capitalized_name$(int index)",
            "return $name$_.get(index);\n",
            "return $name$Builder_.getMessage(index);\n",
            "",
        );
    }

    fn builder_set_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public Builder set$capitalized_name$(\n    int index, $type$ value)",
            r"
                java.util.Objects.requireNonNull(value);
                ensure$capitalized_name$IsMutable();
                $name$_.set(index, value);
                $on_changed$
            ",
            r"
                $name$Builder_.setMessage(index, value);
                $set_has_field_bit$
                $on_changed$
            ",
            "return this;\n",
        );
    }

    fn builder_set_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder set$capitalized_name$(
                int index, $type$.Builder builderForValue) {
              java.util.Objects.requireNonNull(builderForValue);
              return set$capitalized_name$(index, builderForValue.build());
            }
        ",
        );
    }

    fn builder_add_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public Builder add$capitalized_name$($type$ value)",
            r"
                java.util.Objects.requireNonNull(value);
                ensure$capitalized_name$IsMutable();
                $name$_.add(value);
                $on_changed$
            ",
            r"
                $name$Builder_.addMessage(value);
                $set_has_field_bit$
                $on_changed$
            ",
            "return this;\n",
        );
    }

    fn builder_add_at_index_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public Builder add$capitalized_name$(\n    int index, $type$ value)",
            r"
                java.util.Objects.requireNonNull(value);
                ensure$capitalized_name$IsMutable();
                $name$_.add(index, value);
                $on_changed$
            ",
            r"
                $name$Builder_.addMessage(index, value);
                $set_has_field_bit$
                $on_changed$
            ",
            "return this;\n",
        );
    }

    fn builder_add_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder add$capitalized_name$(
                $type$.Builder builderForValue) {
              java.util.Objects.requireNonNull(builderForValue);
              return add$capitalized_name$(builderForValue.build());
            }
        ",
        );
    }

    fn builder_add_builder_at_index_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public Builder add$capitalized_name$(
                int index, $type$.Builder builderForValue) {
              java.util.Objects.requireNonNull(builderForValue);
              return add$capitalized_name$(index, builderForValue.build());
            }
        ",
        );
    }

    fn builder_add_all_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public Builder addAll$capitalized_name$(\n    java.lang.Iterable<? extends $type$> values)",
            r"
                $name$_ = com.google.protobuf.Internal.ProtobufList.concatenate(
                    $name$_, values);
            ",
            "$name$Builder_.addAllMessages(values);\n",
            r"
                if (get$capitalized_name$Count() > 0) {
                  $set_has_field_bit$;
                }
                $on_changed$
                return this;
            ",
        );
    }

    fn builder_clear_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public Builder clear$capitalized_name$()",
            "$name$_ = $empty_list$;\n",
            "$name$Builder_.clear();\n",
            r"
                $clear_has_field_bit$
                $on_changed$
                return this;
            ",
        );
    }

    fn builder_remove_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        nested_builder_function(
            p,
            "$deprecation$public Builder remove$capitalized_name$(int index)",
            r"
                ensure$capitalized_name$IsMutable();
                $name$_.remove(index);
            ",
            "$name$Builder_.remove(index);\n",
            r"
                if (get$capitalized_name$Count() == 0) {
                  $clear_has_field_bit$;
                }
                $on_changed$
                return this;
            ",
        );
    }

    fn builder_get_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public $type$.Builder get$capitalized_name$Builder(
                int index) {
              return internalGet$capitalized_name$FieldBuilder().getBuilder(index);
            }
        ",
        );
    }

    fn builder_get_or_builder_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public $type$OrBuilder get$capitalized_name$OrBuilder(
                int index) {
              if ($name$Builder_ == null) {
                return $name$_.get(index);  } else {
                return $name$Builder_.getMessageOrBuilder(index);
              }
            }
        ",
        );
    }

    fn builder_get_or_builder_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public java.util.List<? extends $type$OrBuilder> 
                 get$capitalized_name$OrBuilderList() {
              if ($name$Builder_ != null) {
                return $name$Builder_.getMessageOrBuilderList();
              } else {
                $name$_.makeImmutable();
                return $name$_;
              }
            }
        ",
        );
    }

    fn builder_add_builder_no_args_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public $type$.Builder add$capitalized_name$Builder() {
              $set_has_field_bit$
              $on_changed$
              return internalGet$capitalized_name$FieldBuilder().addBuilder(
                  $type$.getDefaultInstance());
            }
        ",
        );
    }

    fn builder_add_builder_at_index_no_args_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public $type$.Builder add$capitalized_name$Builder(
                int index) {
              $set_has_field_bit$
              $on_changed$
              return internalGet$capitalized_name$FieldBuilder().addBuilder(
                  index, $type$.getDefaultInstance());
            }
        ",
        );
    }

    fn builder_get_builder_list_method(&self, f: &FieldInfo, p: &mut Printer) {
        f.doc(p);
        p.write(
            r"
            $deprecation$public java.util.List<$type$.Builder> 
                 get$capitalized_name$BuilderList() {
              return internalGet$capitalized_name$FieldBuilder().getBuilderList();
            }
        ",
        );
    }

    fn builder_internal_get_field_builder_method(&self, _: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private com.google.protobuf.RepeatedFieldBuilder<
                $type$, $type$.Builder, $type$OrBuilder> 
                internalGet$capitalized_name$FieldBuilder() {
              if ($name$Builder_ == null) {
                $name$Builder_ = new com.google.protobuf.RepeatedFieldBuilder<
                    $type$, $type$.Builder, $type$OrBuilder>(
                        $name$_,
                        $name$_.isModifiable(),
                        getParentForChildren(),
                        isClean());
                $name$_ = null;
              }
              $set_has_field_bit$
              $on_changed$
              return $name$Builder_;
            }
        ",
        );
    }
}

impl FieldTemplates for Repeated {
    fn interface_members(&self, f: &FieldInfo, p: &mut Printer) {
        self.interface_get_list_method(f, p);
        self.interface_get_method(f, p);
        self.interface_get_count_method(f, p);
        self.interface_get_or_builder_list_method(f, p);
        self.interface_get_or_builder_method(f, p);
    }

    fn members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private com.google.protobuf.Internal.ProtobufList<$type$> $name$_ =
                $empty_list$;
        ",
        );
        extra_field_info(f, p);
        self.get_list_method(f, p);
        self.get_or_builder_list_method(f, p);
        self.get_count_method(f, p);
        self.get_method(f, p);
        self.get_or_builder_method(f, p);
        self.write_field_method(f, p);
    }

    fn builder_members(&self, f: &FieldInfo, p: &mut Printer) {
        p.write(
            r"
            private com.google.protobuf.Internal.ProtobufList<$type$> $name$_ =
                emptyList($type$.class);
        ",
        );
        self.ensure_is_mutable_method(f, p);
        p.write(
            r"
            private com.google.protobuf.RepeatedFieldBuilder<
                $type$, $type$.Builder, $type$OrBuilder> $name$Builder_;

        ",
        );
        self.builder_get_list_method(f, p);
        self.builder_get_count_method(f, p);
        self.builder_get_method(f, p);
        self.builder_set_method(f, p);
        self.builder_set_builder_method(f, p);
        self.builder_add_method(f, p);
        self.builder_add_at_index_method(f, p);
        self.builder_add_builder_method(f, p);
        self.builder_add_builder_at_index_method(f, p);
        self.builder_add_all_method(f, p);
        self.builder_clear_method(f, p);
        self.builder_remove_method(f, p);
        self.builder_get_builder_method(f, p);
        self.builder_get_or_builder_method(f, p);
        self.builder_get_or_builder_list_method(f, p);
        self.builder_add_builder_no_args_method(f, p);
        self.builder_add_builder_at_index_no_args_method(f, p);
        self.builder_get_builder_list_method(f, p);
        self.builder_internal_get_field_builder_method(f, p);
    }

    fn initialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("$name$_ = $empty_list$;\n");
    }

    fn builder_clear_code(&self, _: &FieldInfo, p: &mut Printer) {
        nested_builder_condition(
            p,
            "$name$_ = $empty_list$;\n",
            r"
                $name$_ = null;
                $name$Builder_.clear();
            ",
        );
        p.write("$clear_has_field_bit$;\n");
    }

    fn merging_code(&self, _: &FieldInfo, p: &mut Printer) {
        nested_builder_condition(
            p,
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
            r"
                if (!other.$name$_.isEmpty()) {
                  if ($name$Builder_.isEmpty()) {
                    $name$Builder_.dispose();
                    $name$Builder_ = null;
                    $name$_ = other.$name$_;
                    $set_has_field_bit$
                    $name$Builder_ = 
                      com.google.protobuf.GeneratedMessage.alwaysUseFieldBuilders ?
                         internalGet$capitalized_name$FieldBuilder() : null;
                  } else {
                    $name$Builder_.addAllMessages(other.$name$_);
                    $set_has_field_bit$
                  }
                  $on_changed$
                }
            ",
        );
    }

    fn building_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("if ($get_has_field_bit_from_local$) {\n");
        nested_builder_condition(
            p,
            r"
                $name$_.makeImmutable();
                result.$name$_ = $name$_;
            ",
            "result.$name$_ = $name$Builder_.buildProtobufList();\n",
        );
        p.write("}\n");
    }

    fn builder_parsing_code(&self, f: &FieldInfo, p: &mut Printer) {
        if f.field.kind() == FieldType::Group {
            p.write(
                r"
                $type$ m =
                    input.readGroup($number$,
                        $type$.parser(),
                        extensionRegistry);
            ",
            );
        } else {
            p.write(
                r"
                final int oldLimit = input.pushLimitBeforeMessage();
                $type$ m = $type$.parser().parsePartialFrom(input, extensionRegistry);
                input.popLimitAfterMessage(oldLimit);
            ",
            );
        }
        nested_builder_condition(
            p,
            r"
                ensure$capitalized_name$IsMutable();
                $name$_.add(m);
            ",
            r"
                $name$Builder_.addMessage(m);
                $set_has_field_bit$
                $on_changed$
            ",
        );
    }

    fn serialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("write$capitalized_name$Field(output);\n");
    }

    fn serialized_size_code(&self, _: &FieldInfo, p: &mut Printer) {
        // The indentation is a mistake of `protoc`.
        p.print(
            &[],
            r"
    {
      final int count = $name$_.size();
      for (int i = 0; i < count; i++) {
        size += com.google.protobuf.CodedOutputStream
          .compute$group_or_message$SizeNoTag($name$_.get(i));
      }
      size += $tag_size$ * count;
    }
    ",
        );
    }

    fn field_builder_initialization_code(&self, _: &FieldInfo, p: &mut Printer) {
        p.write("internalGet$capitalized_name$FieldBuilder();\n");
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
