//! Oneofs.

use crate::analyzer::pool::OneofId;
use crate::generator::Printer;
use std::collections::BTreeMap;

use super::field::FieldGenerator;
use crate::languages::java::bit_fields::{bit_field_name, BITS_PER_FIELD};
use crate::languages::java::context::Context;
use crate::languages::java::oneofs::{oneof_variables, write_case_enum};
use crate::languages::java::template::Template;
use crate::languages::java::variables::Variables;

/// Bits in the bit fields with these indexes.
type Masks = BTreeMap<usize, u32>;

/// Writes the code for a oneof.
pub struct OneofGenerator<'a> {
    context: &'a Context<'a>,
    id: OneofId,
    /// Positions of the fields in the message.
    fields: Vec<usize>,
    variables: Variables,
    clear_masks: Masks,
    scalar_masks: Masks,
}

fn write_clearing(masks: &Masks, p: &mut Printer) {
    for (index, mask) in masks {
        let name = bit_field_name(*index);
        p.write_with(
            &[("bits", &name), ("mask", &format!("0x{mask:08x}"))],
            "$bits$ = ($bits$ & ~$mask$);\n",
        );
    }
}

impl<'a> OneofGenerator<'a> {
    /// Takes all fields of the message.
    pub fn new(context: &'a Context<'a>, id: OneofId, all_fields: &[FieldGenerator]) -> Self {
        let mut fields = Vec::new();
        let mut clear_masks = Masks::new();
        let mut scalar_masks = Masks::new();
        for (i, generator) in all_fields.iter().enumerate() {
            let info = &generator.info;
            if info.field.containing_oneof != Some(id) {
                continue;
            }
            fields.push(i);
            let mask = 1 << (info.bit % BITS_PER_FIELD);
            let index = info.bit / BITS_PER_FIELD;
            *clear_masks.entry(index).or_default() |= mask;
            if info.field.message_type.is_none() {
                *scalar_masks.entry(index).or_default() |= mask;
            }
        }
        Self {
            context,
            id,
            fields,
            variables: oneof_variables(context, id),
            clear_masks,
            scalar_masks,
        }
    }

    pub fn write_common_builder_methods(&self, p: &mut Printer) {
        self.variables.with(p, |p| {
            p.write(
                r"
                    private int $oneof_name$Case_ = 0;
                    private java.lang.Object $oneof_name$_;
                    public $oneof_capitalized_name$Case
                        get$oneof_capitalized_name$Case() {
                      return $oneof_capitalized_name$Case.forNumber(
                          $oneof_name$Case_);
                    }

                    public Builder clear$oneof_capitalized_name$() {
                ",
            );
            p.with_indent(|p| write_clearing(&self.clear_masks, p));
            p.write(
                r"
                      $oneof_name$Case_ = 0;
                      $oneof_name$_ = null;
                      onChanged();
                      return this;
                    }


                    private void clear$oneof_capitalized_name$HasBits() {
                ",
            );
            p.with_indent(|p| write_clearing(&self.clear_masks, p));
            p.write("}\n\n");
        });
    }

    /// For `clear` of the builder.
    pub fn write_clear_code(&self, p: &mut Printer) {
        self.variables.with(p, |p| {
            p.write("$oneof_name$Case_ = 0;\n$oneof_name$_ = null;\n");
        });
        write_clearing(&self.clear_masks, p);
    }

    /// For `mergeFrom` with another message.
    pub fn write_merging_code(&self, all_fields: &[FieldGenerator], p: &mut Printer) {
        self.variables.with(p, |p| {
            p.write("switch (other.get$oneof_capitalized_name$Case()) {\n");
            p.with_indent(|p| {
                for generator in self.fields.iter().map(|i| &all_fields[*i]) {
                    let name = generator.info.field.name.to_ascii_uppercase();
                    p.write_with(&[("field_name", &name)], "case $field_name$: {\n");
                    p.with_indent(|p| generator.write(p, |t, f, p| t.merging_code(f, p)));
                    p.write("  break;\n}\n");
                }
            });
            p.write(
                r"
                      case $cap_oneof_name$_NOT_SET: {
                        break;
                      }
                    }
                ",
            );
        });
    }

    /// For the part of `buildPartial` that copies one of the bit fields.
    pub fn write_building_code(&self, bit_field: usize, p: &mut Printer) {
        let Some(mask) = self.scalar_masks.get(&bit_field) else {
            return;
        };
        let name = bit_field_name(bit_field);
        self.variables.with(p, |p| {
            p.write_with(
                &[("bits", &name), ("mask", &format!("0x{mask:08x}"))],
                r"
                    to_$bits$ |= (from_$bits$ & $mask$);
                    if ((from_$bits$ & $mask$) != 0) {
                      result.$oneof_name$Case_ = $oneof_name$Case_;
                      result.$oneof_name$_ = $oneof_name$_;
                    }
                ",
            );
        });
    }

    pub fn write_interface_members(&self, p: &mut Printer) {
        self.variables.with(p, |p| {
            p.write(
                "\n$classname$.$oneof_capitalized_name$Case get$oneof_capitalized_name$Case();\n",
            );
        });
    }

    pub fn write_members(&self, p: &mut Printer) {
        self.variables.with(p, |p| {
            p.write(
                r#"
                    private int $oneof_name$Case_ = 0;
                    @SuppressWarnings("serial")
                    private java.lang.Object $oneof_name$_;
                    public enum $oneof_capitalized_name$Case
                        implements com.google.protobuf.Internal.EnumLite,
                            com.google.protobuf.AbstractMessage.InternalOneOfEnum {
                "#,
            );
            write_case_enum(
                self.context,
                self.id,
                r"
                    /**
                     * @param value The number of the enum to look for.
                     * @return The enum associated with the given number.
                     * @deprecated Use {@link #forNumber(int)} instead.
                     */
                ",
                "public int getNumber() {\n",
                p,
            );
            p.write(
                r"
                    public $oneof_capitalized_name$Case
                    get$oneof_capitalized_name$Case() {
                      return $oneof_capitalized_name$Case.forNumber(
                          $oneof_name$Case_);
                    }

                ",
            );
        });
    }

    fn write_cases(
        &self,
        all_fields: &[FieldGenerator],
        write: impl Fn(&FieldGenerator, &mut Printer),
        p: &mut Printer,
    ) {
        p.write("switch ($oneof_name$Case_) {\n");
        p.with_indent(|p| {
            for generator in self.fields.iter().map(|i| &all_fields[*i]) {
                let number = generator.info.field.number.to_string();
                p.write_with(&[("number", &number)], "case $number$:\n");
                p.with_indent(|p| {
                    write(generator, p);
                    p.write("break;\n");
                });
            }
        });
        p.write("  case 0:\n  default:\n}\n");
    }

    pub fn write_equals_code(&self, all_fields: &[FieldGenerator], p: &mut Printer) {
        self.variables.with(p, |p| {
            p.write("if (!get$oneof_capitalized_name$Case().equals(other.get$oneof_capitalized_name$Case())) return false;\n");
            let write = |field: &FieldGenerator, p: &mut Printer| {
                field.write(p, |t, f, p| t.equals_code(f, p));
            };
            self.write_cases(all_fields, write, p);
        });
    }

    pub fn write_hash_code(&self, all_fields: &[FieldGenerator], p: &mut Printer) {
        self.variables.with(p, |p| {
            let write = |field: &FieldGenerator, p: &mut Printer| {
                field.write(p, |t, f, p| t.hash_code(f, p));
            };
            self.write_cases(all_fields, write, p);
        });
    }
}
