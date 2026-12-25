//! The function that swaps two messages.

use protoc_rs_generator::{sub, Printer};

use super::MessageGenerator;

impl MessageGenerator<'_> {
    pub(super) fn write_swap(&self, p: &mut Printer) {
        if self.has_simple_base_class() {
            return;
        }
        p.emit(
            vec![],
            r#"
            void $Msg$::InternalSwap($Msg$* PROTOBUF_RESTRICT $nonnull$ other) {
              using ::std::swap;
            "#,
        );
        p.with_indent(|p| {
            if self.has_generated_methods() {
                self.write_swap_body(p);
            } else {
                p.format("GetReflection()->Swap(this, other);", &[]);
            }
        });
        p.format("}\n", &[]);
    }

    fn write_swap_body(&self, p: &mut Printer) {
        if self.has_extension_ranges() {
            p.emit(vec![], "$extensions$.InternalSwap(&other->$extensions$);\n");
        }
        let mut members = self.layout.order.iter();
        let is_string = |id| self.context.is_string(id) && !self.context.pool[id].is_repeated();
        if members.any(|id| is_string(*id)) {
            p.emit(
                vec![],
                r#"
                auto* arena = GetArena();
                ABSL_DCHECK_EQ(arena, other->GetArena());
                "#,
            );
        }
        p.format(
            "_internal_metadata_.InternalSwap(&other->_internal_metadata_);\n",
            &[],
        );
        for index in 0..self.layout.hasbit_words() {
            p.emit(
                vec![sub("index", index)],
                "swap($has_bits$[$index$], other->$has_bits$[$index$]);\n",
            );
        }
        self.write_member_swaps(p);
        let oneofs = self.oneofs();
        for oneof in &oneofs {
            let name = self.oneof_name(*oneof);
            p.format("swap(_impl_.$1$_, other->_impl_.$1$_);\n", &[name]);
        }
        for index in 0..oneofs.len() {
            p.emit(
                vec![sub("index", index)],
                "swap($oneof_case$[$index$], other->$oneof_case$[$index$]);\n",
            );
        }
    }

    /// Swaps neighbouring members at once where that is possible.
    fn write_member_swaps(&self, p: &mut Printer) {
        let has_trivial_swap = |id| self.context.has_trivial_swap(id);
        let groups = self
            .layout
            .order
            .chunk_by(|a, b| has_trivial_swap(*a) && has_trivial_swap(*b));
        for group in groups {
            let [first, .., last] = group else {
                self.field(group[0]).swap(p);
                continue;
            };
            p.emit(
                vec![
                    sub("first", self.context.field_member(*first)),
                    sub("last", self.context.field_member(*last)),
                ],
                r#"
                $pbi$::memswap<
                    PROTOBUF_FIELD_OFFSET($Msg$, $last$)
                    + sizeof($Msg$::$last$)
                    - PROTOBUF_FIELD_OFFSET($Msg$, $first$)>(
                        reinterpret_cast<char*>(&$first$),
                        reinterpret_cast<char*>(&other->$first$));
                "#,
            );
        }
    }
}
