//! `--print_free_field_numbers`.

use protoc_rs_analyzer::pool::{DescriptorPool, MessageId, MAX_FIELD_NUMBER};
use std::collections::BTreeSet;

/// One line for every nested message and one for the message itself.
pub(crate) fn free_number_lines(pool: &DescriptorPool, id: MessageId) -> Vec<String> {
    let message = &pool[id];
    let nested = message.nested.iter();
    let mut lines: Vec<String> = nested.flat_map(|id| free_number_lines(pool, *id)).collect();
    let fields = message
        .fields
        .iter()
        .map(|id| (pool[*id].number, pool[*id].number + 1));
    let extensions = message
        .extension_ranges
        .iter()
        .map(|range| (range.start, range.end));
    let reserved = message.reserved_ranges.iter().copied();
    let occupied: BTreeSet<(i32, i32)> = fields.chain(extensions).chain(reserved).collect();

    let mut line = format!("{:<35} free:", message.full_name);
    let mut next = 1;
    for (start, end) in occupied {
        if next >= end {
            continue;
        }
        if next + 1 == start {
            line.push_str(&format!(" {next}"));
        } else if next < start {
            line.push_str(&format!(" {next}-{}", start - 1));
        }
        next = end;
    }
    if next <= MAX_FIELD_NUMBER {
        line.push_str(&format!(" {next}-INF"));
    }
    lines.push(line);
    lines
}
