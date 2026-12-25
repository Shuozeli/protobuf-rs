//! The functions that clear messages and oneofs.

use protoc_rs_analyzer::pool::{FieldId, ValueKind};
use protoc_rs_generator::{call, sub, Printer};

use super::presence::{any_hasbit_condition, HasbitReader};
use super::MessageGenerator;

/// Up to this many bytes are always set to zero, without looking at hasbits.
const MAX_UNCONDITIONAL_SIZE: usize = 4;

impl MessageGenerator<'_> {
    fn write_member_clears(&self, p: &mut Printer) {
        let context = self.context;
        let is_zeroed = |id: FieldId| context.can_clear_by_zeroing(id);
        let zeroed = self.layout.order.iter().filter(|id| is_zeroed(**id));
        let size: usize = zeroed.map(|id| context.alignment(*id)).sum();
        let merge_zeroed = size > MAX_UNCONDITIONAL_SIZE;
        // The members that are set to zero come first in each group.
        let belongs = |group: &[FieldId], id: FieldId| {
            let last = is_zeroed(group[group.len() - 1]);
            last == is_zeroed(id) || last && (group.len() == 1 || merge_zeroed)
        };
        let mut reader = HasbitReader::new(
            r#"
            cached_has_bits = this_.$has_bits$[$index$];
            "#,
        );
        for group in self.group_members(&self.layout.order, belongs) {
            let ends_with_zeroed = is_zeroed(group[group.len() - 1]);
            if group.len() == 1 || ends_with_zeroed && !merge_zeroed {
                self.write_group_clear(p, &group, &mut reader);
                continue;
            }
            reader.read(p, self.layout.hasbit_word(group[0]));
            p.emit(
                vec![
                    sub("cond", any_hasbit_condition(self.layout.mask(&group))),
                    call("clear_field_chunk", |p| {
                        self.write_group_clear(p, &group, &mut reader);
                    }),
                ],
                r#"
                if ($cond$) {
                  $clear_field_chunk$;
                }
                "#,
            );
        }
    }

    fn write_group_clear(&self, p: &mut Printer, group: &[FieldId], reader: &mut HasbitReader) {
        let is_zeroed = |id: &FieldId| self.context.can_clear_by_zeroing(*id);
        let count = group.iter().filter(|id| is_zeroed(id)).count();
        let (zeroed, others) = group.split_at(count);
        match zeroed {
            [] => {}
            [only] => self.field(*only).clear_message(p),
            [first, .., last] => p.emit(
                vec![
                    sub("start", self.context.field_member(*first)),
                    sub("end", self.context.field_member(*last)),
                ],
                r#"
                ::memset(&this_.$start$, 0,
                         static_cast<::size_t>(
                             reinterpret_cast<char*>(&this_.$end$) -
                             reinterpret_cast<char*>(&this_.$start$)) +
                             sizeof($end$));
                "#,
            ),
        }
        for id in others {
            let node = &self.context.pool[*id];
            // Overwriting a number is faster than looking at the hasbit.
            let is_number = !matches!(node.value_kind(), ValueKind::Message | ValueKind::String);
            if is_number && !node.is_repeated() {
                self.field(*id).clear_message(p);
                continue;
            }
            reader.read(p, self.layout.hasbit_word(*id));
            p.emit(
                vec![
                    sub("cond", self.hasbit_condition(*id)),
                    call("clear_field", |p| self.field(*id).clear_message(p)),
                ],
                r#"
                if ($cond$) {
                  $clear_field$;
                }
                "#,
            );
        }
    }

    pub(super) fn write_clear(&self, p: &mut Printer) {
        if self.has_simple_base_class() {
            return;
        }
        let write_extensions = |p: &mut Printer| {
            if self.has_extension_ranges() {
                p.emit(vec![], "this_.$extensions$.Clear();");
            }
        };
        let write_oneofs = |p: &mut Printer| {
            for oneof in self.oneofs() {
                p.emit(
                    vec![sub("name", self.oneof_name(oneof))],
                    r#"
                    this_.clear_$name$();
                    "#,
                );
            }
        };
        let write_hasbits = |p: &mut Printer| {
            if self.layout.has_hasbits() {
                p.emit(
                    vec![],
                    r#"
                    this_.$has_bits$.Clear();
                    "#,
                );
            }
        };
        p.emit(
            vec![
                call("maybe_clear_extensions", write_extensions),
                call("clear_fields", |p| self.write_member_clears(p)),
                call("clear_oneofs", write_oneofs),
                call("maybe_clear_hasbits", write_hasbits),
            ],
            r#"
            PROTOBUF_NO_CUSTOM_VTABLE_INLINE
            void $Msg$::Clear(MessageLite& base) {
              $Msg$& this_ = static_cast<$Msg$&>(base);

              // @@protoc_insertion_point(message_clear_start:$full_name$)
              $pbi$::TSanWrite(&this_._impl_);
              ::uint32_t cached_has_bits [[maybe_unused]] = 0;

              $maybe_clear_extensions$;
              $clear_fields$;
              $clear_oneofs$;
              $maybe_clear_hasbits$;
              this_._internal_metadata_.Clear<$unknown_fields_type$>();
            }
#if !defined(PROTOBUF_CUSTOM_VTABLE)
            PROTOBUF_NOINLINE void $Msg$::Clear() { Clear(*this); }
#endif  // PROTOBUF_CUSTOM_VTABLE
            "#,
        );
    }

    /// Writes the functions that clear the field that is set in a oneof.
    pub(super) fn write_oneof_clear(&self, p: &mut Printer) {
        for (index, oneof) in self.oneofs().into_iter().enumerate() {
            let name = self.oneof_name(oneof);
            let write_field = |p: &mut Printer, id: FieldId| {
                let kind = self.context.pool[id].value_kind();
                if matches!(kind, ValueKind::String | ValueKind::Message) {
                    self.field(id).clear(p);
                } else {
                    p.format("// No need to clear\n", &[]);
                }
            };
            let write_cases = |p: &mut Printer| {
                for id in self.oneof_fields(oneof) {
                    p.emit(
                        vec![
                            sub("Name", self.camel_case_name(*id)),
                            call("body", |p| write_field(p, *id)),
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
                    sub("name", name),
                    sub("NAME", name.to_ascii_uppercase()),
                    sub("index", index),
                    call("cases", write_cases),
                ],
                r#"
                void $Msg$::clear_$name$() {
                // @@protoc_insertion_point(one_of_clear_start:$full_name$)
                  $pbi$::TSanWrite(&_impl_);
                  switch ($name$_case()) {
                    $cases$;
                    case $NAME$_NOT_SET: {
                      break;
                    }
                  }
                  $oneof_case$[$index$] = $NAME$_NOT_SET;
                }
                "#,
            );
            p.print_raw("\n");
        }
    }
}
