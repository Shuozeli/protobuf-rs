//! Fields with a message from `wrappers.proto`.

use crate::generator::Printer;
use crate::languages::csharp::field::{FieldGenerator, FieldInfo};
use crate::languages::csharp::primitive_field::{write_value_equals, write_value_hash};

pub(crate) struct WrapperField<'a> {
    pub(crate) info: FieldInfo<'a>,
}

impl WrapperField<'_> {
    fn write_oneof_members(&self, printer: &mut Printer) {
        printer.print(
            &[],
            "private static readonly pb::FieldCodec<$type_name$> _oneof_$name$_codec = $codec$;\n",
        );
        self.info.write_doc_comment(printer);
        self.info.write_member_attributes(printer);
        printer.print(
            &[],
            r#"$access_level$ $type_name$ $property_name$ {
  get { return $has_property_check$ ? ($type_name$) $oneof_name$_ : ($type_name$) null; }
  set {
    $oneof_name$_ = value;
    $oneof_name$Case_ = value == null ? $oneof_property_name$OneofCase.None : $oneof_property_name$OneofCase.$oneof_case_name$;
  }
}
"#,
        );
    }
}

impl FieldGenerator for WrapperField<'_> {
    fn info(&self) -> &FieldInfo<'_> {
        &self.info
    }

    fn write_members(&self, printer: &mut Printer) {
        if self.info.oneof.is_some() {
            return self.write_oneof_members(printer);
        }
        printer.print(
            &[],
            r#"private static readonly pb::FieldCodec<$type_name$> _single_$name$_codec = $codec$;
private $type_name$ $name$_;
"#,
        );
        self.info.write_doc_comment(printer);
        self.info.write_member_attributes(printer);
        printer.print(
            &[],
            r#"$access_level$ $type_name$ $property_name$ {
  get { return $name$_; }
  set {
    $name$_ = value;
  }
}

"#,
        );
    }

    fn write_cloning(&self, printer: &mut Printer) {
        printer.print(&[], "$property_name$ = other.$property_name$;\n");
    }

    fn write_merging(&self, printer: &mut Printer) {
        printer.print(
            &[],
            match self.info.oneof.is_some() {
                true => "$property_name$ = other.$property_name$;\n",
                false => {
                    r#"if (other.$has_property_check$) {
  if ($has_not_property_check$ || other.$property_name$ != $default_value$) {
    $property_name$ = other.$property_name$;
  }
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
                true => "$property_name$ = _oneof_$name$_codec.Read($maybe_ref_input$);\n",
                false => {
                    r#"$type_name$ value = _single_$name$_codec.Read($maybe_ref_input$);
if ($has_not_property_check$ || value != $default_value$) {
  $property_name$ = value;
}
"#
                }
            },
        );
    }

    fn write_serialization(&self, printer: &mut Printer) {
        printer.print(
            &[],
            match self.info.oneof.is_some() {
                true => {
                    r#"if ($has_property_check$) {
  _oneof_$name$_codec.WriteTagAndValue($maybe_ref_output$, ($type_name$) $oneof_name$_);
}
"#
                }
                false => {
                    r#"if ($has_property_check$) {
  _single_$name$_codec.WriteTagAndValue($maybe_ref_output$, $property_name$);
}
"#
                }
            },
        );
    }

    fn write_size(&self, printer: &mut Printer) {
        let codec = match self.info.oneof.is_some() {
            true => "_oneof_",
            false => "_single_",
        };
        printer.print(
            &[("codec_prefix", codec)],
            r#"if ($has_property_check$) {
  size += $codec_prefix$$name$_codec.CalculateSizeWithTag($property_name$);
}
"#,
        );
    }

    fn write_equals(&self, printer: &mut Printer) {
        write_value_equals(printer, self.info.value_type, "Nullable");
    }

    fn write_hash(&self, printer: &mut Printer) {
        write_value_hash(printer, self.info.value_type, "Nullable");
    }
}
