//! Fields with a number, enum value, string or bytes.

use crate::generator::Printer;
use crate::languages::csharp::field::{supports_presence_api, FieldGenerator, FieldInfo};
use crate::schema::FieldType;

/// Floating-point numbers are compared by their bits.
fn floating_point_name(field_type: FieldType) -> Option<&'static str> {
    match field_type {
        FieldType::Float => Some("Single"),
        FieldType::Double => Some("Double"),
        _ => None,
    }
}

/// `nullable` is part of the name of the comparer.
pub(crate) fn write_value_equals(printer: &mut Printer, field_type: FieldType, nullable: &str) {
    match floating_point_name(field_type) {
        Some(name) => printer.print(
            &[("nullable", nullable), ("type", name)],
            "if (!pbc::ProtobufEqualityComparers.Bitwise$nullable$$type$EqualityComparer.Equals($property_name$, other.$property_name$)) return false;\n",
        ),
        None => printer.print(
            &[],
            "if ($property_name$ != other.$property_name$) return false;\n",
        ),
    }
}

/// `nullable` is part of the name of the comparer.
pub(crate) fn write_value_hash(printer: &mut Printer, field_type: FieldType, nullable: &str) {
    match floating_point_name(field_type) {
        Some(name) => printer.print(
            &[("nullable", nullable), ("type", name)],
            "if ($has_property_check$) hash ^= pbc::ProtobufEqualityComparers.Bitwise$nullable$$type$EqualityComparer.GetHashCode($property_name$);\n",
        ),
        None => printer.print(
            &[],
            "if ($has_property_check$) hash ^= $property_name$.GetHashCode();\n",
        ),
    }
}

/// Size of a value if it is the same for all values.
fn fixed_size(field_type: FieldType) -> Option<&'static str> {
    match field_type {
        FieldType::Fixed32 | FieldType::Sfixed32 | FieldType::Float => Some("4"),
        FieldType::Fixed64 | FieldType::Sfixed64 | FieldType::Double => Some("8"),
        FieldType::Bool => Some("1"),
        _ => None,
    }
}

pub(crate) struct PrimitiveField<'a> {
    pub(crate) info: FieldInfo<'a>,
}

impl PrimitiveField<'_> {
    fn is_enum(&self) -> bool {
        self.info.value_type == FieldType::Enum
    }

    /// The value as an argument of methods that take numbers for enums.
    fn argument(&self) -> &'static str {
        match self.is_enum() {
            true => "(int) $property_name$",
            false => "$property_name$",
        }
    }

    /// The value that is assigned in setters.
    fn checked_value(&self) -> &'static str {
        match self.info.is_value_type {
            true => "value",
            false => "pb::ProtoPreconditions.CheckNotNull(value, \"value\")",
        }
    }

    fn write_oneof_members(&self, printer: &mut Printer) {
        self.info.write_doc_comment(printer);
        self.info.write_member_attributes(printer);
        printer.print(
            &[("value", self.checked_value())],
            r#"$access_level$ $type_name$ $property_name$ {
  get { return $has_property_check$ ? ($type_name$) $oneof_name$_ : $default_value$; }
  set {
    $oneof_name$_ = $value$;
    $oneof_name$Case_ = $oneof_property_name$OneofCase.$oneof_case_name$;
  }
}
"#,
        );
        self.info.write_oneof_presence_members(printer);
    }

    fn write_property(&self, printer: &mut Printer) {
        let has_presence = supports_presence_api(self.info.field);
        let is_value_type = self.info.is_value_type;
        printer.print(&[], "$access_level$ $type_name$ $property_name$ {\n");
        printer.print(
            &[],
            match (has_presence, is_value_type) {
                (true, true) => {
                    "  get { if (($has_bits$ & $has_bit$) != 0) { return $name$_; } else { return $default_value_access$; } }\n"
                }
                (true, false) => "  get { return $name$_ ?? $default_value_access$; }\n",
                (false, _) => "  get { return $name$_; }\n",
            },
        );
        printer.print(&[], "  set {\n");
        if has_presence && is_value_type {
            printer.print(&[], "    $has_bits$ |= $has_bit$;\n");
        }
        printer.print(
            &[("value", self.checked_value())],
            "    $name$_ = $value$;\n  }\n}\n",
        );
    }

    fn write_presence_members(&self, printer: &mut Printer) {
        let (check, clearing) = match self.info.is_value_type {
            true => ("($has_bits$ & $has_bit$) != 0", "$has_bits$ &= ~$has_bit$"),
            false => ("$name$_ != null", "$name$_ = null"),
        };
        printer.print(
            &[],
            "/// <summary>Gets whether the \"$descriptor_name$\" field is set</summary>\n",
        );
        self.info.write_member_attributes(printer);
        let template =
            format!("$access_level$ bool Has$property_name$ {{\n  get {{ return {check}; }}\n}}\n");
        printer.print(&[], &template);
        printer.print(
            &[],
            "/// <summary>Clears the value of the \"$descriptor_name$\" field</summary>\n",
        );
        self.info.write_member_attributes(printer);
        let template =
            format!("$access_level$ void Clear$property_name$() {{\n  {clearing};\n}}\n");
        printer.print(&[], &template);
    }
}

impl FieldGenerator for PrimitiveField<'_> {
    fn info(&self) -> &FieldInfo<'_> {
        &self.info
    }

    fn write_members(&self, printer: &mut Printer) {
        if self.info.oneof.is_some() {
            return self.write_oneof_members(printer);
        }
        if self.info.field.has_presence() {
            printer.print(
                &[],
                "private readonly static $type_name$ $property_name$DefaultValue = $default_value$;\n\n",
            );
        }
        // Null stands for a string that is not set.
        printer.print(
            &[],
            match self.info.is_value_type {
                true => "private $type_name$ $name$_$initial_value$;\n",
                false => "private $type_name$$nrt_annotation$ $name$_$initial_value$;\n",
            },
        );
        self.info.write_doc_comment(printer);
        self.info.write_member_attributes(printer);
        self.write_property(printer);
        if supports_presence_api(self.info.field) {
            self.write_presence_members(printer);
        }
    }

    fn write_cloning(&self, printer: &mut Printer) {
        printer.print(
            &[],
            match self.info.oneof.is_some() {
                true => "$property_name$ = other.$property_name$;\n",
                false => "$name$_ = other.$name$_;\n",
            },
        );
    }

    fn write_merging(&self, printer: &mut Printer) {
        printer.print(
            &[],
            match self.info.oneof.is_some() {
                true => "$property_name$ = other.$property_name$;\n",
                false => {
                    r#"if (other.$has_property_check$) {
  $property_name$ = other.$property_name$;
}
"#
                }
            },
        );
    }

    fn write_parsing(&self, printer: &mut Printer) {
        printer.print(
            &[],
            match (self.is_enum(), self.info.oneof.is_some()) {
                (true, true) => {
                    r#"$oneof_name$_ = input.ReadEnum();
$oneof_name$Case_ = $oneof_property_name$OneofCase.$oneof_case_name$;
"#
                }
                (true, false) => "$property_name$ = ($type_name$) input.ReadEnum();\n",
                (false, _) => "$property_name$ = input.Read$capitalized_type_name$();\n",
            },
        );
    }

    fn write_serialization(&self, printer: &mut Printer) {
        printer.print(
            &[],
            r#"if ($has_property_check$) {
  output.WriteRawTag($tag_bytes$);
  output.Write$capitalized_type_name$("#,
        );
        printer.print(&[], self.argument());
        printer.print(&[], ");\n}\n");
    }

    fn write_size(&self, printer: &mut Printer) {
        printer.print(&[], "if ($has_property_check$) {\n  size += $tag_size$ + ");
        match fixed_size(self.info.value_type) {
            Some(size) => printer.print(&[("size", size)], "$size$"),
            None => {
                printer.print(
                    &[],
                    "pb::CodedOutputStream.Compute$capitalized_type_name$Size(",
                );
                printer.print(&[], self.argument());
                printer.print(&[], ")");
            }
        }
        printer.print(&[], ";\n}\n");
    }

    fn write_equals(&self, printer: &mut Printer) {
        write_value_equals(printer, self.info.value_type, "");
    }

    fn write_hash(&self, printer: &mut Printer) {
        write_value_hash(printer, self.info.value_type, "");
    }
}
