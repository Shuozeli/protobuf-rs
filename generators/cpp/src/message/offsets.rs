//! The numbers that let reflection find the members.

use protoc_rs_generator::{sub, Printer};

use super::MessageGenerator;

impl MessageGenerator<'_> {
    /// Writes where the members are. Returns how many numbers it wrote.
    pub fn write_offsets(&self, p: &mut Printer) -> usize {
        let mut count = 0;
        self.with_variables(p, |p| count = self.write_all_offsets(p));
        count
    }

    fn write_all_offsets(&self, p: &mut Printer) -> usize {
        let is_map_entry = self.is_map_entry();
        let has_hasbits = self.layout.has_hasbits() || is_map_entry;
        let has_extensions = self.has_extension_ranges();
        let oneofs = self.oneofs();
        let fields = &self.node().fields;

        let mut bitmap = 0;
        let mut offsets = 1 + fields.len() + oneofs.len();
        let bits = [
            (0, has_hasbits),
            (1, has_extensions),
            (2, !oneofs.is_empty()),
            (7, has_hasbits),
        ];
        for (bit, _) in bits.iter().filter(|(_, is_set)| *is_set) {
            bitmap |= 1 << bit;
            offsets += 1;
        }
        p.format("0x$1$, // bitmap\n", &[&format!("{bitmap:03x}")]);
        if has_hasbits {
            p.emit(vec![], "PROTOBUF_FIELD_OFFSET($classtype$, $has_bits$),\n");
        }
        if has_extensions {
            p.emit(
                vec![],
                "PROTOBUF_FIELD_OFFSET($classtype$, $extensions$),\n",
            );
        }
        if !oneofs.is_empty() {
            p.emit(
                vec![],
                "PROTOBUF_FIELD_OFFSET($classtype$, $oneof_case$[0]),\n",
            );
        }
        if has_hasbits {
            p.format("$1$, // hasbit index offset\n", &[&offsets.to_string()]);
        }
        let write_member = |p: &mut Printer, member: &str, tag: &str| {
            p.emit(
                vec![sub("member", member), sub("tag", tag)],
                "PROTOBUF_FIELD_OFFSET($classtype$, $member$)$tag$,\n",
            );
        };
        for id in fields {
            let member = match self.context.real_oneof(*id) {
                Some(oneof) => format!("_impl_.{}_", self.oneof_name(oneof)),
                None => self.context.field_member(*id),
            };
            let tag = if self.context.is_micro_string(*id) {
                " | ::_pbi::kMicroStringOffsetTag"
            } else {
                ""
            };
            write_member(p, &member, tag);
        }
        for oneof in oneofs {
            write_member(p, &format!("_impl_.{}_", self.oneof_name(oneof)), "");
        }
        if is_map_entry {
            p.format("0,\n1,\n", &[]);
        } else if has_hasbits {
            for id in fields {
                match self.layout.hasbit(*id) {
                    Some(index) => p.format(&format!("{index},\n"), &[]),
                    None => p.format("~0u,\n", &[]),
                }
            }
        }
        offsets + if has_hasbits { fields.len() } else { 0 }
    }

    /// Writes where the offsets of the message start.
    pub fn write_schema(&self, p: &mut Printer, offset: usize) {
        self.with_variables(p, |p| {
            p.emit(
                vec![sub("offset", offset)],
                r#"
                {$offset$, sizeof($classtype$)},
                "#,
            );
        });
    }
}
