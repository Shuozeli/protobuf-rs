//! Fields with a message, except for wrappers.

use crate::generator::Printer;
use crate::languages::csharp::field::{supports_presence_api, FieldGenerator, FieldInfo};
use crate::schema::FieldType;

pub(crate) struct MessageField<'a> {
    pub(crate) info: FieldInfo<'a>,
}

impl MessageField<'_> {
    fn write_oneof_members(&self, printer: &mut Printer) {
        self.info.write_doc_comment(printer);
        self.info.write_member_attributes(printer);
        printer.print(
            &[],
            r#"$access_level$ $type_name$$nrt_annotation$ $property_name$ {
  get { return $has_property_check$ ? ($type_name$) $oneof_name$_ : null; }
  set {
    $oneof_name$_ = value;
    $oneof_name$Case_ = value == null ? $oneof_property_name$OneofCase.None : $oneof_property_name$OneofCase.$oneof_case_name$;
  }
}
"#,
        );
        self.info.write_oneof_presence_members(printer);
    }
}

impl FieldGenerator for MessageField<'_> {
    fn info(&self) -> &FieldInfo<'_> {
        &self.info
    }

    fn write_members(&self, printer: &mut Printer) {
        if self.info.oneof.is_some() {
            return self.write_oneof_members(printer);
        }
        printer.print(&[], "private $type_name$$nrt_annotation$ $name$_;\n");
        self.info.write_doc_comment(printer);
        self.info.write_member_attributes(printer);
        printer.print(
            &[],
            r#"$access_level$ $type_name$$nrt_annotation$ $property_name$ {
  get { return $name$_; }
  set {
    $name$_ = value;
  }
}
"#,
        );
        if !supports_presence_api(self.info.field) {
            return;
        }
        printer.print(
            &[],
            "/// <summary>Gets whether the $descriptor_name$ field is set</summary>\n",
        );
        self.info.write_member_attributes(printer);
        printer.print(
            &[],
            r#"$access_level$ bool Has$property_name$ {
  get { return $name$_ != null; }
}
/// <summary>Clears the value of the $descriptor_name$ field</summary>
"#,
        );
        self.info.write_member_attributes(printer);
        printer.print(
            &[],
            r#"$access_level$ void Clear$property_name$() {
  $name$_ = null;
}
"#,
        );
    }

    fn write_cloning(&self, printer: &mut Printer) {
        printer.print(
            &[],
            match self.info.oneof.is_some() {
                true => "$property_name$ = other.$property_name$.Clone();\n",
                false => "$name$_ = other.$has_property_check$ ? other.$name$_.Clone() : null;\n",
            },
        );
    }

    fn write_merging(&self, printer: &mut Printer) {
        printer.print(
            &[],
            match self.info.oneof.is_some() {
                true => {
                    r#"if ($property_name$ == null) {
  $property_name$ = new $type_name$();
}
$property_name$.MergeFrom(other.$property_name$);
"#
                }
                false => {
                    r#"if (other.$has_property_check$) {
  if ($has_not_property_check$) {
    $property_name$ = new $type_name$();
  }
  $property_name$.MergeFrom(other.$property_name$);
}
"#
                }
            },
        );
    }

    fn write_parsing(&self, printer: &mut Printer) {
        printer.print(
            &[],
            match self.info.oneof.is_some() {
                true => {
                    r#"$type_name$ subBuilder = new $type_name$();
if ($has_property_check$) {
  subBuilder.MergeFrom($property_name$);
}
input.Read$capitalized_type_name$(subBuilder);
$property_name$ = subBuilder;
"#
                }
                false => {
                    r#"if ($has_not_property_check$) {
  $property_name$ = new $type_name$();
}
input.Read$capitalized_type_name$($property_name$);
"#
                }
            },
        );
    }

    fn write_serialization(&self, printer: &mut Printer) {
        printer.print(
            &[],
            r#"if ($has_property_check$) {
  output.WriteRawTag($tag_bytes$);
  output.Write$capitalized_type_name$($property_name$);
"#,
        );
        if self.info.field.kind() == FieldType::Group {
            printer.print(&[], "  output.WriteRawTag($end_tag_bytes$);\n");
        }
        printer.print(&[], "}\n");
    }

    fn write_size(&self, printer: &mut Printer) {
        printer.print(
            &[],
            r#"if ($has_property_check$) {
  size += $tag_size$ + pb::CodedOutputStream.Compute$capitalized_type_name$Size($property_name$);
}
"#,
        );
    }

    fn write_equals(&self, printer: &mut Printer) {
        printer.print(
            &[],
            "if (!object.Equals($property_name$, other.$property_name$)) return false;\n",
        );
    }

    fn write_hash(&self, printer: &mut Printer) {
        printer.print(
            &[],
            "if ($has_property_check$) hash ^= $property_name$.GetHashCode();\n",
        );
    }
}
