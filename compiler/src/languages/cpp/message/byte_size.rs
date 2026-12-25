//! The function that returns the size of a serialized message.

use crate::analyzer::pool::FieldId;
use crate::generator::{call, sub, Printer};

use super::presence::{any_hasbit_condition, HasbitReader};
use super::MessageGenerator;
use crate::languages::cpp::field_traits::fixed_size;
use crate::languages::cpp::fields::tag_size;

impl MessageGenerator<'_> {
    /// Size of a member with its tag if it does not depend on the value.
    fn fixed_member_size(&self, id: FieldId) -> Option<usize> {
        let node = &self.context.pool[id];
        if node.is_repeated() || !node.has_presence() {
            return None;
        }
        let size = fixed_size(node.kind())?;
        Some(tag_size(node.number, node.kind()) + size)
    }

    /// Groups of members that are handled together. In some of the groups all
    /// members have the same fixed size.
    fn byte_size_groups(&self) -> Vec<Vec<FieldId>> {
        let is_required = |id: FieldId| self.context.pool[id].is_required();
        let members = self.layout.order.iter().copied();
        let (mut fixed, others): (Vec<_>, Vec<_>) =
            members.partition(|id| self.fixed_member_size(*id).is_some());
        fixed.sort_by_key(|id| (self.layout.hasbit_word(*id), self.fixed_member_size(*id)));
        let fixed = self.group_members(&fixed, |group, id| {
            self.fixed_member_size(group[0]) == self.fixed_member_size(id)
        });
        let mut groups = self.group_members(&others, |group, id| {
            is_required(group[0]) == is_required(id)
        });
        // Those with hasbits in the same word are next to each other.
        for group in fixed {
            let word = self.layout.hasbit_word(group[0]);
            let mut words = groups.iter().map(|other| self.layout.hasbit_word(other[0]));
            let position = words.position(|other| other == word);
            groups.insert(position.unwrap_or(groups.len()), group);
        }
        groups
    }

    fn write_member_sizes(&self, p: &mut Printer) {
        let mut reader = HasbitReader::new(
            r#"
            cached_has_bits = this_.$has_bits$[$index$];
            "#,
        );
        for group in self.byte_size_groups() {
            let word = self.layout.hasbit_word(group[0]);
            if let Some(size) = self.fixed_member_size(group[0]) {
                reader.read(p, word);
                self.write_fixed_sizes(p, &group, size);
                continue;
            }
            let has_check = group.len() > 1;
            let check = if has_check {
                reader.read(p, word);
                format!("if ({}) ", any_hasbit_condition(self.layout.mask(&group)))
            } else {
                " ".to_string()
            };
            let write_sizes = |p: &mut Printer| {
                for id in &group {
                    self.write_comment(p, *id);
                    reader.read(p, self.layout.hasbit_word(*id));
                    self.write_member_size(p, *id);
                }
            };
            p.emit(
                vec![
                    sub("check", check),
                    call("update_byte_size_for_chunk", write_sizes),
                ],
                r#"
                $check${
                  $update_byte_size_for_chunk$;
                }
                "#,
            );
        }
    }

    fn write_fixed_sizes(&self, p: &mut Printer, group: &[FieldId], size: usize) {
        let mask = match group {
            [only] => 1 << (self.layout.hasbit(*only).unwrap_or(0) % 32),
            _ => self.layout.mask(group),
        };
        let count = if mask.is_power_of_two() {
            "static_cast<bool>"
        } else {
            "::absl::popcount"
        };
        p.emit(
            vec![
                sub("mask", format!("0x{mask:08x}U")),
                sub("popcount", count),
                sub("fsize", size),
            ],
            r#"
            total_size += $popcount$($mask$ & cached_has_bits) * $fsize$;
            "#,
        );
    }

    fn write_member_size(&self, p: &mut Printer, id: FieldId) {
        let write_size = |p: &mut Printer| {
            self.write_if_set(p, id, |p| self.field(id).byte_size(p));
        };
        p.emit(
            vec![
                sub("condition", self.hasbit_condition(id)),
                call("check_nondefault_and_emit_body", write_size),
            ],
            r#"
            if ($condition$) {
              $check_nondefault_and_emit_body$;
            }
            "#,
        );
    }

    fn write_oneof_sizes(&self, p: &mut Printer) {
        for oneof in self.oneofs() {
            let name = self.oneof_name(oneof);
            let write_cases = |p: &mut Printer| {
                for id in self.oneof_fields(oneof) {
                    self.write_comment(p, *id);
                    p.emit(
                        vec![
                            sub("field_name", self.camel_case_name(*id)),
                            call("field_byte_size", |p| self.field(*id).byte_size(p)),
                        ],
                        r#"
                        case k$field_name$: {
                          $field_byte_size$;
                          break;
                        }
                        "#,
                    );
                }
            };
            p.emit(
                vec![
                    sub("oneof_name", name),
                    sub("oneof_case_name", name.to_ascii_uppercase()),
                    call("case_per_field", write_cases),
                ],
                r#"
                switch (this_.$oneof_name$_case()) {
                  $case_per_field$;
                  case $oneof_case_name$_NOT_SET: {
                    break;
                  }
                }
                "#,
            );
        }
    }

    pub(super) fn write_byte_size(&self, p: &mut Printer) {
        if self.has_simple_base_class() {
            return;
        }
        if self.is_message_set() {
            p.emit(
                vec![],
                r#"
                PROTOBUF_NO_CUSTOM_VTABLE_INLINE
                ::size_t $Msg$::ByteSizeLong(const MessageLite& base) {
                  const $Msg$& this_ = static_cast<const $Msg$&>(base);
                  $annotate_bytesize$;
                  // @@protoc_insertion_point(message_set_byte_size_start:$full_name$)
                  ::size_t total_size = this_.$extensions$.MessageSetByteSize();
                  if (ABSL_PREDICT_FALSE(this_.$have_unknown_fields$)) {
                    total_size += ::_pbi::ComputeUnknownMessageSetItemsSize(
                        this_.$unknown_fields$);
                  }
                  this_.$cached_size$.Set(::_pbi::ToCachedSize(total_size));
                  return total_size;
                }
#if !defined(PROTOBUF_CUSTOM_VTABLE)
                ::size_t $Msg$::ByteSizeLong() const { return ByteSizeLong(*this); }
#endif  // PROTOBUF_CUSTOM_VTABLE
                "#,
            );
            p.print_raw("\n");
            return;
        }
        let write_extensions = |p: &mut Printer| {
            if self.has_extension_ranges() {
                p.emit(
                    vec![],
                    r#"
                    total_size += this_.$extensions$.ByteSize();
                    "#,
                );
            }
        };
        let write_prefetch = |p: &mut Printer| {
            // It is not worth it for small messages.
            let is_small = match self.layout.order.as_slice() {
                [] => true,
                [only] => !self.context.pool[*only].is_repeated(),
                _ => false,
            };
            if !is_small {
                p.emit(
                    vec![],
                    r#"
                    ::_pbi::Prefetch5LinesFrom7Lines(&this_);
                    "#,
                );
            }
        };
        let write_unknown_fields = |p: &mut Printer| {
            if self.has_descriptor_methods() {
                p.emit(
                    vec![],
                    r#"
                    return this_.MaybeComputeUnknownFieldsSize(total_size,
                                                               &this_.$cached_size$);
                    "#,
                );
            } else {
                p.emit(
                    vec![],
                    r#"
                    if (ABSL_PREDICT_FALSE(this_.$have_unknown_fields$)) {
                      total_size += this_.$unknown_fields$.size();
                    }
                    this_.$cached_size$.Set(::_pbi::ToCachedSize(total_size));
                    return total_size;
                    "#,
                );
            }
        };
        p.emit(
            vec![
                call("handle_extension_set", write_extensions),
                call("prefetch", write_prefetch),
                call("handle_fields", |p| self.write_member_sizes(p)),
                call("handle_oneof_fields", |p| self.write_oneof_sizes(p)),
                call("handle_unknown_fields", write_unknown_fields),
            ],
            r#"
            PROTOBUF_NO_CUSTOM_VTABLE_INLINE
            ::size_t $Msg$::ByteSizeLong(const MessageLite& base) {
              const $Msg$& this_ = static_cast<const $Msg$&>(base);
              $annotate_bytesize$;
              // @@protoc_insertion_point(message_byte_size_start:$full_name$)
              ::size_t total_size = 0;
              $handle_extension_set$;

              ::uint32_t cached_has_bits [[maybe_unused]] = 0;

              $prefetch$;
              $handle_fields$;
              $handle_oneof_fields$;
              $handle_unknown_fields$;
            }
#if !defined(PROTOBUF_CUSTOM_VTABLE)
            ::size_t $Msg$::ByteSizeLong() const { return ByteSizeLong(*this); }
#endif  // !PROTOBUF_CUSTOM_VTABLE
            "#,
        );
    }
}
