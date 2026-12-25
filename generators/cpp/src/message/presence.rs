//! Conditions that say whether fields are set.

use protoc_rs_analyzer::pool::{FieldId, ValueKind};
use protoc_rs_generator::{call, sub, Printer};

use super::MessageGenerator;

/// Whether one of the hasbits is set in the word that was read last.
pub(super) fn any_hasbit_condition(mask: u32) -> String {
    format!("BatchCheckHasBit(cached_has_bits, 0x{mask:08x}U)")
}

impl MessageGenerator<'_> {
    /// Whether the hasbit of a member is set in the word that was read last.
    pub(super) fn hasbit_condition(&self, id: FieldId) -> String {
        let mask = 1u32 << (self.layout.hasbit(id).unwrap_or(0) % 32);
        format!("CheckHasBit(cached_has_bits, 0x{mask:08x}U)")
    }

    /// Whether a field without presence does not have its default value, or
    /// a field in a oneof is set.
    fn value_condition(&self, prefix: &str, id: FieldId) -> String {
        if let Some(oneof) = self.context.real_oneof(id) {
            let oneof = self.oneof_name(oneof);
            return format!("{prefix}{oneof}_case() == k{}", self.camel_case_name(id));
        }
        let getter = format!("{prefix}_internal_{}()", self.context.field_name(id));
        match self.context.pool[id].value_kind() {
            ValueKind::String => format!("!{getter}.empty()"),
            ValueKind::Float => format!("::absl::bit_cast<::uint32_t>({getter}) != 0"),
            ValueKind::Double => format!("::absl::bit_cast<::uint64_t>({getter}) != 0"),
            _ => format!("{getter} != 0"),
        }
    }

    /// Whether a hasbit is not enough to know that the field is set.
    fn needs_value_check(&self, id: FieldId) -> bool {
        let is_oneof = self.context.real_oneof(id).is_some();
        is_oneof || self.has_hint_only(id)
    }

    fn has_hint_only(&self, id: FieldId) -> bool {
        self.context.has_hint_hasbit(id) && !self.context.pool[id].is_repeated()
    }

    /// Writes code that uses the value of a field of `this_`, and a check of
    /// the value if it is needed.
    pub(super) fn write_if_set(
        &self,
        p: &mut Printer,
        id: FieldId,
        mut write: impl FnMut(&mut Printer),
    ) {
        if self.needs_value_check(id) {
            self.write_with_value_check(p, "this_.", id, write);
        } else {
            write(p);
        }
    }

    fn write_with_value_check(
        &self,
        p: &mut Printer,
        prefix: &str,
        id: FieldId,
        write: impl FnMut(&mut Printer),
    ) {
        p.emit(
            vec![
                sub("condition", self.value_condition(prefix, id)),
                call("emit_body", write),
            ],
            r#"
            if ($condition$) {
              $emit_body$;
            }
            "#,
        );
    }

    /// Writes code that merges a member. Its hasbit is set in `from`.
    pub(super) fn write_if_mergeable(
        &self,
        p: &mut Printer,
        id: FieldId,
        mut write: impl FnMut(&mut Printer),
    ) {
        if !self.has_hint_only(id) {
            write(p);
        } else if self.context.is_arena_string(id) {
            p.emit(
                vec![
                    sub("condition", self.value_condition("from.", id)),
                    call("emit_body", write),
                ],
                r#"
                if ($condition$) {
                  $emit_body$;
                } else if ($this_field$.IsDefault()) {
                  this_._internal_set_$name$("");
                }
                "#,
            );
        } else {
            self.write_with_value_check(p, "from.", id, write);
        }
    }

    pub(super) fn write_hasbit_check(&self, p: &mut Printer, prefix: &str) {
        p.emit(
            vec![sub("prefix", prefix)],
            r#"
            if constexpr (::_pbi::DebugHardenCheckHasBitConsistency()) {
              $prefix$CheckHasBitConsistency();
            }
            "#,
        );
    }

    /// Splits members into groups. The function gets the current group and
    /// says whether another member belongs to it. All members of a group have
    /// their hasbits in the same word.
    pub(super) fn group_members(
        &self,
        members: &[FieldId],
        belongs: impl Fn(&[FieldId], FieldId) -> bool,
    ) -> Vec<Vec<FieldId>> {
        let mut groups: Vec<Vec<FieldId>> = Vec::new();
        for id in members {
            let same_word = |group: &[FieldId]| {
                self.layout.hasbit_word(group[0]) == self.layout.hasbit_word(*id)
            };
            match groups.last_mut() {
                Some(group) if same_word(group) && belongs(group, *id) => group.push(*id),
                _ => groups.push(vec![*id]),
            }
        }
        groups
    }
}

/// Reads the words with hasbits into a local variable, but only when needed.
pub(super) struct HasbitReader {
    template: &'static str,
    word: Option<usize>,
}

impl HasbitReader {
    pub(super) fn new(template: &'static str) -> Self {
        Self {
            template,
            word: None,
        }
    }

    pub(super) fn read(&mut self, p: &mut Printer, word: Option<usize>) {
        if let Some(index) = word.filter(|_| self.word != word) {
            p.emit(vec![sub("index", index)], self.template);
            self.word = word;
        }
    }

    pub(super) fn is_first(&self) -> bool {
        self.word.is_none()
    }
}
