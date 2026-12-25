//! The accessors of fields and oneofs.

use crate::analyzer::pool::{Element, FieldId, ValueKind};
use crate::generator::{call, sub, Printer};
use crate::schema::AnnotationSemantic;

use super::extension_accessors::write_extension_accessors;
use super::MessageGenerator;
use crate::languages::cpp::names::camel_case;
use crate::languages::cpp::variable;

impl MessageGenerator<'_> {
    /// Oneof members without a hasbit have an internal function that says
    /// whether they are set.
    fn has_internal_hazzer(&self, id: FieldId) -> bool {
        let kind = self.context.pool[id].value_kind();
        self.context.real_oneof(id).is_some() && kind == ValueKind::Message
    }

    /// Whether the message type of the field, or of the values of the map, is
    /// from another file.
    pub(super) fn is_in_other_file(&self, id: FieldId) -> bool {
        let pool = self.context.pool;
        let entry = pool[id].message_type.filter(|_| pool.is_map(id));
        let value = entry.map(|entry| pool[entry].fields[1]);
        value.is_some_and(|value| self.context.is_cross_file_message(value))
            || self.context.is_cross_file_message(id)
    }

    pub(super) fn write_accessor_declarations(&self, p: &mut Printer) {
        let fields = self.members_and_oneof_fields();
        if !fields.is_empty() {
            let write_constants = |p: &mut Printer| {
                for id in &fields {
                    p.emit(
                        vec![
                            sub("kField", self.context.field_constant(*id))
                                .annotated_as(self.context.annotation(Element::Field(*id), None)),
                            sub("number", self.context.pool[*id].number),
                        ],
                        r#"
                        $kField$ = $number$,
                        "#,
                    );
                }
            };
            p.emit(
                vec![call("kFields", write_constants)],
                r#"
                enum : int {
                  $kFields$,
                };
                "#,
            );
        }
        for id in fields {
            variable::with(p, self.field(id).variables(), |p| {
                self.write_field_declarations(p, id);
            });
        }
        if self.has_extension_ranges() {
            write_extension_accessors(p);
        }
        for oneof in self.oneofs() {
            let name = self.oneof_name(oneof);
            let element = Element::Oneof(oneof);
            let annotation = self
                .context
                .annotation(element, Some(AnnotationSemantic::Set));
            p.emit(
                vec![
                    sub("oneof_name", name),
                    sub("clear_oneof_name", format!("clear_{name}")).annotated_as(annotation),
                    sub("OneOfName", camel_case(name, true)),
                ],
                r#"
                void $clear_oneof_name$();
                $OneOfName$Case $oneof_name$_case() const;
                "#,
            );
        }
    }

    fn write_field_declarations(&self, p: &mut Printer, id: FieldId) {
        let node = &self.context.pool[id];
        let name = self.context.field_name(id);
        let annotation = |semantic| self.context.annotation(Element::Field(id), semantic);
        let write_sizer = |p: &mut Printer| {
            if node.is_repeated() {
                p.emit(
                    vec![sub("name_size", format!("{name}_size")).annotated_as(annotation(None))],
                    r#"
                    [[nodiscard]] $DEPRECATED $int $name_size$() const;
                    "#,
                );
            }
        };
        let write_hazzer = |p: &mut Printer| {
            if node.has_presence() {
                p.emit(
                    vec![sub("has_name", format!("has_{name}")).annotated_as(annotation(None))],
                    r#"
                    [[nodiscard]] $DEPRECATED $bool $has_name$() const;
                    "#,
                );
            }
        };
        let write_clearer = |p: &mut Printer| {
            p.emit(
                vec![sub("clear_name", format!("clear_{name}"))
                    .annotated_as(annotation(Some(AnnotationSemantic::Set)))],
                r#"
                $DEPRECATED $void $clear_name$() ;
                "#,
            );
        };
        p.emit(
            vec![
                sub("field_comment", self.context.field_comment(id)),
                call("sizer", write_sizer),
                call("hazzer", write_hazzer),
                call("clearer", write_clearer),
                call("accessors", |p| self.field(id).accessor_declarations(p)),
            ],
            r#"
            // $field_comment$
            $sizer$;
            $hazzer$;
            $clearer$;
            $accessors$;
            "#,
        );
    }

    pub(super) fn write_private_accessor_declarations(&self, p: &mut Printer) {
        for id in self.members_and_oneof_fields() {
            let field = self.field(id);
            let name = self.context.field_name(id);
            let annotation = || self.context.annotation(Element::Field(id), None);
            let write_sizer = |p: &mut Printer| {
                if self.context.pool[id].is_repeated() {
                    p.emit(
                        vec![sub("_internal_name_size", format!("_internal_{name}_size"))
                            .annotated_as(annotation())],
                        r#"
                        int $_internal_name_size$() const;
                        "#,
                    );
                }
            };
            let write_hazzer = |p: &mut Printer| {
                if self.has_internal_hazzer(id) {
                    p.emit(
                        vec![sub("_internal_has_name", format!("_internal_has_{name}"))
                            .annotated_as(annotation())],
                        r#"
                        bool $_internal_has_name$() const;
                        "#,
                    );
                }
            };
            variable::with(p, field.variables(), |p| {
                p.emit(
                    vec![
                        sub("field_comment", self.context.field_comment(id)),
                        call("internal_sizer", write_sizer),
                        call("internal_hazzer", write_hazzer),
                        call("private_accessors", |p| {
                            field.private_accessor_declarations(p);
                        }),
                    ],
                    r#"
                    // $field_comment$
                    $internal_sizer$;
                    $internal_hazzer$;
                    $private_accessors$;
                    "#,
                );
            });
        }
    }

    /// Writes the functions that are defined in the header.
    pub fn write_inline_methods(&self, p: &mut Printer) {
        if self.is_map_entry() {
            return;
        }
        self.with_variables(p, |p| {
            self.write_inline_accessors(p);
            for oneof in self.oneofs() {
                let name = self.oneof_name(oneof);
                p.emit(
                    vec![
                        sub("oneof_name", format!("{name}_case"))
                            .annotated_as(self.context.annotation(Element::Oneof(oneof), None)),
                        sub("OneofName", format!("{}Case", camel_case(name, true))),
                        sub("oneof_index", self.context.pool[oneof].index),
                    ],
                    r#"
                    inline $Msg$::$OneofName$ $Msg$::$oneof_name$() const {
                      return $Msg$::$OneofName$($oneof_case$[$oneof_index$]);
                    }
                    "#,
                );
            }
        });
    }

    fn write_inline_accessors(&self, p: &mut Printer) {
        p.emit(vec![], "// $Msg$\n\n");
        for id in &self.node().fields {
            self.write_comment(p, *id);
            variable::with(p, self.field(*id).variables(), |p| {
                self.write_field_accessors(p, *id);
            });
        }
        for oneof in self.oneofs() {
            let name = self.oneof_name(oneof);
            p.emit(
                vec![
                    sub("oneof_index", self.context.pool[oneof].index),
                    sub("oneof_name", name),
                    sub("cap_oneof_name", name.to_ascii_uppercase()),
                ],
                r#"
                inline bool $Msg$::has_$oneof_name$() const {
                  return $oneof_name$_case() != $cap_oneof_name$_NOT_SET;
                }
                inline void $Msg$::clear_has_$oneof_name$() {
                  $oneof_case$[$oneof_index$] = $cap_oneof_name$_NOT_SET;
                }
                "#,
            );
        }
    }

    fn write_field_accessors(&self, p: &mut Printer, id: FieldId) {
        let node = &self.context.pool[id];
        if node.is_repeated() {
            p.emit(
                vec![],
                r#"
                inline int $Msg$::_internal_$name$_size() const {
                  return static_cast<int>(_internal_$name$().size());
                }
                inline int $Msg$::$name$_size() const {
                  $annotate_size$;
                  return _internal_$name$_size();
                }
                "#,
            );
        } else if let Some(oneof) = self.context.real_oneof(id) {
            p.emit(
                vec![],
                r#"
                inline bool $Msg$::has_$name$() const {
                  $annotate_has$;
                  return $has_field$;
                }
                "#,
            );
            if self.has_internal_hazzer(id) {
                p.emit(
                    vec![],
                    r#"
                    inline bool $Msg$::_internal_has_$name$() const {
                      return $has_field$;
                    }
                    "#,
                );
            }
            p.emit(
                vec![sub("oneof_index", self.context.pool[oneof].index)],
                r#"
                inline void $Msg$::set_has_$name$() {
                  $oneof_case$[$oneof_index$] = k$field_name$;
                }
                "#,
            );
        } else if node.has_presence() {
            self.write_hazzer(p, id);
        }
        if !self.is_in_other_file(id) {
            self.write_field_clear(p, id, "inline ");
        }
        self.field(id).inline_accessors(p);
        p.print_raw("\n");
    }

    fn write_hazzer(&self, p: &mut Printer, id: FieldId) {
        let is_message = self.context.pool[id].value_kind() == ValueKind::Message;
        let write_assumption = |p: &mut Printer| {
            if is_message {
                p.emit(vec![], "PROTOBUF_ASSUME(!value || $field_$ != nullptr);");
            }
        };
        p.emit(
            vec![call("ASSUME", write_assumption)],
            r#"
            inline bool $Msg$::has_$name$() const {
              $annotate_has$;
              bool value = CheckHasBit($has_bits_array$, $has_mask$);
              $ASSUME$;
              return value;
            }
            "#,
        );
    }

    /// Writes `clear_` for a field.
    pub(super) fn write_field_clear(&self, p: &mut Printer, id: FieldId, inline: &str) {
        let field = self.field(id);
        let write_body = |p: &mut Printer| {
            if self.context.real_oneof(id).is_some() {
                p.emit(
                    vec![call("clearing_code", |p| field.clear(p))],
                    r#"
                    if ($has_field$) {
                      $clearing_code$;
                      clear_has_$oneof_name$();
                    }
                    "#,
                );
            } else {
                field.clear(p);
                p.emit(
                    vec![],
                    r#"
                    ClearHasBit($has_bits_array$, $has_mask$);
                    "#,
                );
            }
        };
        variable::with(p, field.variables(), |p| {
            p.emit(
                vec![sub("inline", inline), call("body", write_body)],
                r#"
                $inline$void $Msg$::clear_$name$() {
                  $pbi$::TSanWrite(&_impl_);
                  $body$;
                  $annotate_clear$;
                }
                "#,
            );
        });
    }
}
