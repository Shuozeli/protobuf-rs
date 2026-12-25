//! The function that serializes a message.

use protoc_rs_analyzer::pool::{FieldId, OneofId};
use protoc_rs_generator::{call, sub, Printer};

use super::presence::{any_hasbit_condition, HasbitReader};
use super::MessageGenerator;

/// Something that is written at once, in the order of the field numbers.
enum Part {
    /// Members that have their hasbits in the same word.
    Members(Vec<FieldId>),
    Oneof(OneofId, Vec<FieldId>),
    /// The first number and the one after the last.
    Extensions(i32, i32),
}

impl MessageGenerator<'_> {
    fn add_field(&self, parts: &mut Vec<Part>, id: FieldId) {
        let oneof = self.context.real_oneof(id);
        let word = self.layout.hasbit_word(id);
        match (parts.last_mut(), oneof) {
            (Some(Part::Oneof(last, ids)), Some(oneof)) if *last == oneof => ids.push(id),
            (_, Some(oneof)) => parts.push(Part::Oneof(oneof, vec![id])),
            (Some(Part::Members(ids)), None) if self.layout.hasbit_word(ids[0]) == word => {
                ids.push(id);
            }
            (_, None) => parts.push(Part::Members(vec![id])),
        }
    }

    /// Splits everything the message can have into parts.
    fn parts(&self) -> Vec<Part> {
        let mut parts = Vec::new();
        let ranges = self.node().extension_ranges.iter();
        let mut ranges: Vec<(i32, i32)> = ranges.map(|range| (range.start, range.end)).collect();
        ranges.sort_unstable();
        let mut ranges = ranges.into_iter().peekable();
        let mut add_ranges = |parts: &mut Vec<Part>, limit: Option<i32>| {
            let is_before = |start: i32| limit.is_none_or(|limit| start <= limit);
            while let Some((start, end)) = ranges.next_if(|(start, _)| is_before(*start)) {
                if let Some(Part::Extensions(_, last_end)) = parts.last_mut() {
                    *last_end = end;
                } else {
                    parts.push(Part::Extensions(start, end));
                }
            }
        };
        for id in self.context.fields_by_number(self.id) {
            add_ranges(&mut parts, Some(self.context.pool[id].number));
            self.add_field(&mut parts, id);
        }
        add_ranges(&mut parts, None);
        parts
    }

    fn write_member(&self, p: &mut Printer, id: FieldId) {
        self.write_comment(p, id);
        let write_body = |p: &mut Printer| {
            self.write_if_set(p, id, |p| self.field(id).serialize(p));
        };
        p.emit(
            vec![
                call("body", write_body),
                sub("cond", self.hasbit_condition(id)),
            ],
            r#"
            if ($cond$) {
              $body$;
            }
            "#,
        );
        p.print_raw("\n");
    }

    fn write_members(&self, p: &mut Printer, ids: &[FieldId]) {
        let write_all = |p: &mut Printer| {
            for id in ids {
                self.write_member(p, *id);
            }
        };
        if ids.len() == 1 {
            write_all(p);
            return;
        }
        p.emit(
            vec![
                sub("cond", any_hasbit_condition(self.layout.mask(ids))),
                call("body", write_all),
            ],
            r#"
            if ($cond$) {
              $body$;
            }
            "#,
        );
    }

    fn write_oneof(&self, p: &mut Printer, oneof: OneofId, ids: &[FieldId]) {
        if let [only] = ids {
            self.write_comment(p, *only);
            self.write_if_set(p, *only, |p| self.field(*only).serialize(p));
            p.print_raw("\n");
            return;
        }
        let write_cases = |p: &mut Printer| {
            for id in ids {
                p.emit(
                    vec![
                        sub("Name", self.camel_case_name(*id)),
                        call("body", |p| self.field(*id).serialize(p)),
                    ],
                    r#"
                    case k$Name$: {
                      $body$;
                      break;
                    }
                    "#,
                );
            }
        };
        p.emit(
            vec![
                sub("name", self.oneof_name(oneof)),
                call("cases", write_cases),
            ],
            r#"
            switch (this_.$name$_case()) {
              $cases$;
              default:
                break;
            }
            "#,
        );
    }

    fn write_parts(&self, p: &mut Printer) {
        let parts = self.parts();
        let is_extension = |part: &&Part| matches!(part, Part::Extensions(..));
        let extension_parts = parts.iter().filter(is_extension).count();
        let mut reader = HasbitReader::new(
            r#"
            cached_has_bits = this_._impl_._has_bits_[$index$];
            "#,
        );
        for part in &parts {
            match part {
                Part::Members(ids) => {
                    reader.read(p, self.layout.hasbit_word(ids[0]));
                    self.write_members(p, ids);
                }
                Part::Oneof(oneof, ids) => self.write_oneof(p, *oneof, ids),
                Part::Extensions(..) if extension_parts == 1 => {
                    p.emit(
                        vec![],
                        r#"
                        // All extensions.
                        target = this_.$extensions$._InternalSerializeAll(&default_instance(),
                                                                          target, stream);
                        "#,
                    );
                }
                Part::Extensions(start, end) => {
                    p.emit(
                        vec![sub("start", start), sub("end", end)],
                        r#"
                        // Extension range [$start$, $end$)
                        target = this_.$extensions$._InternalSerialize(
                            &default_instance(), $start$, $end$, target, stream);
                        "#,
                    );
                }
            }
        }
    }

    pub(super) fn write_serialize(&self, p: &mut Printer) {
        if self.has_simple_base_class() {
            return;
        }
        if self.is_message_set() {
            p.emit(
                vec![],
                r#"
                PROTOBUF_NO_CUSTOM_VTABLE_INLINE
                $uint8$* $nullable$ $Msg$::_InternalSerialize(
                    const $pb$::MessageLite& base, $uint8$* $nullable$ target,
                    $pb$::io::EpsCopyOutputStream* $nonnull$ stream) {
                  const $Msg$& this_ = static_cast<const $Msg$&>(base);
                  $annotate_serialize$ target =
                      this_.$extensions$
                          .InternalSerializeMessageSetWithCachedSizesToArray(
                              &default_instance(), target, stream);
                  target = ::_pbi::InternalSerializeUnknownMessageSetItemsToArray(
                      this_.$unknown_fields$, target, stream);
                  return target;
                }
#if !defined(PROTOBUF_CUSTOM_VTABLE)
                $uint8$* $nullable$ $Msg$::_InternalSerialize(
                    $uint8$* $nullable$ target,
                    $pb$::io::EpsCopyOutputStream* $nonnull$ stream) const {
                  return _InternalSerialize(*this, target, stream);
                }
#endif  // !PROTOBUF_CUSTOM_VTABLE
                "#,
            );
            return;
        }
        let write_unknown_fields = |p: &mut Printer| {
            if self.has_descriptor_methods() {
                p.emit(
                    vec![],
                    r#"
                    target =
                        ::_pbi::WireFormat::InternalSerializeUnknownFieldsToArray(
                            this_.$unknown_fields$, target, stream);
                    "#,
                );
            } else {
                p.emit(
                    vec![],
                    r#"
                    target = stream->WriteRaw(
                        this_.$unknown_fields$.data(),
                        static_cast<int>(this_.$unknown_fields$.size()), target);
                    "#,
                );
            }
        };
        let write_body = |p: &mut Printer| {
            p.emit(
                vec![
                    call("handle_lazy_fields", |p| self.write_parts(p)),
                    call("handle_unknown_fields", write_unknown_fields),
                ],
                r#"
                $uint32$ cached_has_bits = 0;
                (void)cached_has_bits;

                $handle_lazy_fields$;
                if (ABSL_PREDICT_FALSE(this_.$have_unknown_fields$)) {
                  $handle_unknown_fields$;
                }
                "#,
            );
        };
        p.emit(
            vec![
                call("has_bit_consistency", |p| {
                    self.write_hasbit_check(p, "this_.")
                }),
                call("ifdef", write_body),
            ],
            r#"
            PROTOBUF_NO_CUSTOM_VTABLE_INLINE
            $uint8$* $nullable$ $Msg$::_InternalSerialize(
                const $pb$::MessageLite& base, $uint8$* $nullable$ target,
                $pb$::io::EpsCopyOutputStream* $nonnull$ stream) {
              const $Msg$& this_ = static_cast<const $Msg$&>(base);
              $annotate_serialize$;
              $has_bit_consistency$;
              // @@protoc_insertion_point(serialize_to_array_start:$full_name$)
              $ifdef$;
              // @@protoc_insertion_point(serialize_to_array_end:$full_name$)
              return target;
            }
#if !defined(PROTOBUF_CUSTOM_VTABLE)
            $uint8$* $nullable$ $Msg$::_InternalSerialize(
                $uint8$* $nullable$ target,
                $pb$::io::EpsCopyOutputStream* $nonnull$ stream) const {
              return _InternalSerialize(*this, target, stream);
            }
#endif  // !PROTOBUF_CUSTOM_VTABLE
            "#,
        );
    }
}
