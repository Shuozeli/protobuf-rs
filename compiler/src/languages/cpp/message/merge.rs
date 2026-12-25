//! The functions that merge and copy messages.

use crate::analyzer::pool::FieldId;
use crate::generator::{call, sub, Printer};

use super::presence::{any_hasbit_condition, HasbitReader};
use super::MessageGenerator;
use crate::languages::cpp::variable;

impl MessageGenerator<'_> {
    fn write_member_merges(&self, p: &mut Printer) {
        let mut reader = HasbitReader::new(
            r#"
            cached_has_bits = from.$has_bits$[$index$];
            "#,
        );
        for group in self.group_members(&self.layout.order, |_, _| true) {
            reader.read(p, self.layout.hasbit_word(group[0]));
            if let [only] = group.as_slice() {
                self.write_member_merge(p, *only, false);
                continue;
            }
            let write_members = |p: &mut Printer| {
                for id in &group {
                    self.write_member_merge(p, *id, true);
                }
            };
            p.emit(
                vec![
                    sub("cond", any_hasbit_condition(self.layout.mask(&group))),
                    call("body", write_members),
                ],
                r#"
                if ($cond$) {
                  $body$;
                }
                "#,
            );
        }
    }

    fn write_member_merge(&self, p: &mut Printer, id: FieldId, in_group: bool) {
        let field = self.field(id);
        let write_merge = |p: &mut Printer| {
            // The hasbits are merged at the end, so numbers can be copied.
            let is_copied = self.context.pool[id].has_presence() && field.has_trivial_copy();
            if in_group && is_copied {
                field.copy_construct(p);
            } else {
                self.write_if_mergeable(p, id, |p| field.merge(p));
            }
        };
        variable::with(p, field.variables(), |p| {
            p.emit(
                vec![
                    sub("condition", self.hasbit_condition(id)),
                    call("merge_field", write_merge),
                ],
                r#"
                if ($condition$) {
                  $merge_field$;
                }
                "#,
            );
        });
    }

    fn write_oneof_merges(&self, p: &mut Printer) {
        for oneof in self.oneofs() {
            let name = self.oneof_name(oneof);
            let write_cases = |p: &mut Printer| {
                for id in self.oneof_fields(oneof) {
                    p.emit(
                        vec![
                            sub("Label", self.camel_case_name(*id)),
                            call("body", |p| self.field(*id).merge(p)),
                        ],
                        r#"
                        case k$Label$: {
                          $body$;
                          break;
                        }
                        "#,
                    );
                }
            };
            p.emit(
                vec![
                    sub("name", name),
                    sub("NAME", name.to_ascii_uppercase()),
                    sub("index", self.context.pool[oneof].index),
                    call("cases", write_cases),
                ],
                r#"
                if (const uint32_t oneof_from_case =
                        from.$oneof_case$[$index$]) {
                  const uint32_t oneof_to_case = this_.$oneof_case$[$index$];
                  const bool oneof_needs_init = oneof_to_case != oneof_from_case;
                  if (oneof_needs_init) {
                    if (oneof_to_case != 0) {
                      this_.clear_$name$();
                    }
                    this_.$oneof_case$[$index$] = oneof_from_case;
                  }

                  switch (oneof_from_case) {
                    $cases$;
                    case $NAME$_NOT_SET:
                      break;
                  }
                }
                "#,
            );
        }
    }

    pub(super) fn write_merge(&self, p: &mut Printer) {
        if self.has_simple_base_class() {
            return;
        }
        let write_arena = |p: &mut Printer| {
            let mut fields = self.fields.values();
            if self.has_extension_ranges() || fields.any(|field| field.merge_requires_arena()) {
                p.emit(
                    vec![],
                    r#"
                    $pb$::Arena* arena = this_.GetArena();
                    "#,
                );
            }
        };
        let write_hasbits = |p: &mut Printer| match self.layout.hasbit_words() {
            0 => {}
            1 => {
                p.emit(
                    vec![],
                    r#"
                    this_.$has_bits$[0] |= cached_has_bits;
                    "#,
                );
            }
            _ => {
                p.emit(
                    vec![],
                    r#"
                    this_.$has_bits$.Or(from.$has_bits$);
                    "#,
                );
            }
        };
        let write_extensions = |p: &mut Printer| {
            if self.has_extension_ranges() {
                p.emit(
                    vec![],
                    r#"
                    this_.$extensions$.MergeFrom(arena, &default_instance(),
                                                 from.$extensions$, from.GetArena());
                    "#,
                );
            }
        };
        p.emit(
            vec![
                call("has_bit_consistency", |p| {
                    self.write_hasbit_check(p, "from.")
                }),
                call("get_arena", write_arena),
                call("merge_fields", |p| self.write_member_merges(p)),
                call("merge_hasbits", write_hasbits),
                call("merge_oneof", |p| self.write_oneof_merges(p)),
                call("merge_extensions", write_extensions),
            ],
            r#"
            void $Msg$::MergeImpl($pb$::MessageLite& to_msg,
                                  const $pb$::MessageLite& from_msg) {
              $Msg$& this_ = static_cast<$Msg$&>(to_msg);
              auto& from = static_cast<const $Msg$&>(from_msg);
              $has_bit_consistency$;
              $get_arena$;
              $annotate_mergefrom$;
              // @@protoc_insertion_point(class_specific_merge_from_start:$full_name$)
              $DCHK$_NE(&from, &this_);
              $uint32$ cached_has_bits = 0;
              (void)cached_has_bits;

              $merge_fields$;
              $merge_hasbits$;
              $merge_oneof$;
              $merge_extensions$;
              this_._internal_metadata_.MergeFrom<$unknown_fields_type$>(
                  from._internal_metadata_);
            }
            "#,
        );
    }

    pub(super) fn write_copy_from(&self, p: &mut Printer) {
        if !self.has_simple_base_class() {
            p.emit(
                vec![],
                r#"
                void $Msg$::CopyFrom(const $Msg$& from) {
                  // @@protoc_insertion_point(class_specific_copy_from_start:$full_name$)
                  if (&from == this) return;
                  Clear();
                  MergeFrom(from);
                }
                "#,
            );
        }
    }
}
