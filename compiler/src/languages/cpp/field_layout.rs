//! The order of the members of a message, which leaves little padding and
//! puts what is used together into the same cache lines.

use std::collections::HashMap;

use crate::analyzer::pool::{FieldId, MessageId, ValueKind};

use crate::languages::cpp::context::Context;
use crate::languages::cpp::parse_table::{FastEntry, ParseTable};

/// The most fields that can be together at the start. All of them have to
/// have their hasbit in the first word.
const MAX_FIRST_FIELDS: usize = 32;
const MAX_FIELD_NUMBER: f32 = 536_870_911.0;

/// How early the members come. The first ones are parsed with fast entries.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Group {
    Fast,
    Repeated,
    Other,
}

/// Fields of a similar type are next to each other, in this order.
#[derive(Clone, Copy, PartialEq, Eq)]
enum Family {
    Repeated,
    String,
    Message,
    ZeroInitializable,
    Other,
}

const FAMILIES: [Family; 5] = [
    Family::Repeated,
    Family::String,
    Family::Message,
    Family::ZeroInitializable,
    Family::Other,
];

/// Fields that together have the size of a bigger one.
#[derive(Debug, Clone, Default)]
struct Block {
    fields: Vec<FieldId>,
    /// The average field number.
    location: f32,
    size: usize,
}

impl Block {
    fn append(&mut self, other: &Block) {
        let count = self.fields.len() as f32;
        let other_count = other.fields.len() as f32;
        let total = (self.fields.len() + other.fields.len()) as f32;
        self.location = (self.location * count + other.location * other_count) / total;
        self.size += other.size;
        self.fields.extend_from_slice(&other.fields);
    }
}

fn sort_by_location(blocks: &mut [Block]) {
    blocks.sort_by(|a, b| a.location.total_cmp(&b.location));
}

/// Joins blocks to bigger ones.
fn consolidate(mut blocks: Vec<Block>, count: usize) -> Vec<Block> {
    sort_by_location(&mut blocks);
    let join = |blocks: &[Block]| {
        let mut joined = Block::default();
        for block in blocks {
            joined.append(block);
        }
        joined
    };
    blocks.chunks(count).map(join).collect()
}

/// Fills up incomplete blocks with others and then adds the remaining ones.
fn merge_into(blocks: &mut Vec<Block>, mut others: Vec<Block>) {
    if others.is_empty() {
        return;
    }
    blocks.sort_by_key(|block| block.size);
    others.sort_by_key(|block| std::cmp::Reverse(block.size));
    let mut next = 0;
    for block in blocks.iter_mut() {
        while others.get(next).is_some_and(|o| block.size + o.size > 8) {
            next += 1;
        }
        if next == others.len() {
            break;
        }
        block.append(&others.remove(next));
    }
    blocks.append(&mut others);
}

/// The members outside of oneofs and their hasbits.
#[derive(Debug, Default)]
pub struct FieldLayout {
    pub order: Vec<FieldId>,
    hasbits: HashMap<FieldId, usize>,
}

impl FieldLayout {
    pub fn hasbit(&self, field: FieldId) -> Option<usize> {
        self.hasbits.get(&field).copied()
    }

    pub fn hasbit_word(&self, field: FieldId) -> Option<usize> {
        self.hasbit(field).map(|index| index / 32)
    }

    pub fn has_hasbits(&self) -> bool {
        !self.hasbits.is_empty()
    }

    pub fn hasbit_words(&self) -> usize {
        self.hasbits.len().div_ceil(32)
    }

    /// A mask with the hasbits of fields that are in the same word. It has
    /// all bits if no other field is in the word.
    pub fn mask(&self, fields: &[FieldId]) -> u32 {
        let bits = fields.iter().filter_map(|field| self.hasbit(*field));
        let mask = bits.clone().fold(0u32, |mask, bit| mask | 1 << (bit % 32));
        let word = bits.min().unwrap_or(0) / 32;
        let bits_in_word = (self.hasbits.len() - 32 * word).min(32);
        if mask.count_ones() as usize == bits_in_word {
            u32::MAX
        } else {
            mask
        }
    }
}

impl Context<'_> {
    pub fn alignment(&self, field: FieldId) -> usize {
        let node = &self.pool[field];
        match node.value_kind() {
            _ if node.is_repeated() => 8,
            ValueKind::Bool => 1,
            ValueKind::Int32 | ValueKind::Uint32 | ValueKind::Enum | ValueKind::Float => 4,
            _ => 8,
        }
    }

    fn family(&self, field: FieldId) -> Family {
        let node = &self.pool[field];
        match node.value_kind() {
            _ if node.is_repeated() => Family::Repeated,
            ValueKind::String => Family::String,
            ValueKind::Message => Family::Message,
            _ if self.can_initialize_by_zeroing(field) => Family::ZeroInitializable,
            _ => Family::Other,
        }
    }

    fn is_parsed_fast(&self, table: &ParseTable, field: FieldId) -> bool {
        table.fast.iter().any(|entry| match entry {
            FastEntry::Field { index, .. } => table.fields[*index].id == field,
            _ => false,
        })
    }

    fn blocks(&self, fields: &[FieldId]) -> Vec<Block> {
        let with_alignment = |alignment: usize| -> Vec<Block> {
            let fields = fields.iter().copied();
            let fields = fields.filter(|id| self.alignment(*id) == alignment);
            let block = |id| Block {
                fields: vec![id],
                location: self.pool[id].number as f32,
                size: alignment,
            };
            fields.map(block).collect()
        };
        let mut four_bytes = with_alignment(4);
        four_bytes.extend(consolidate(with_alignment(1), 4));
        let mut blocks = with_alignment(8);
        blocks.extend(consolidate(four_bytes, 2));
        blocks
    }

    pub fn field_layout(&self, message: MessageId) -> FieldLayout {
        let ids = self.pool[message].fields.iter().copied();
        let ids: Vec<FieldId> = ids.filter(|id| self.real_oneof(*id).is_none()).collect();
        let mut by_number = ids.clone();
        by_number.sort_by_key(|id| self.pool[*id].number);
        let table = self.parse_table(message, &by_number, |_| None);
        let group = |id: &FieldId| {
            if self.is_parsed_fast(&table, *id) {
                Group::Fast
            } else if self.pool[*id].is_repeated() {
                Group::Repeated
            } else {
                Group::Other
            }
        };

        let group_blocks = |wanted: Group| {
            FAMILIES.map(|family| {
                let members = ids.iter().copied();
                let members =
                    members.filter(|id| group(id) == wanted && self.family(*id) == family);
                self.blocks(&members.collect::<Vec<_>>())
            })
        };
        let mut fast = group_blocks(Group::Fast);
        let mut other = group_blocks(Group::Other);
        let first_fields = ids.iter().filter(|id| group(id) != Group::Repeated);
        if first_fields.count() <= MAX_FIRST_FIELDS {
            for (blocks, others) in fast.iter_mut().zip(&mut other) {
                merge_into(blocks, std::mem::take(others));
            }
        }

        let mut order = Vec::new();
        let mut ends_with_incomplete_block = false;
        let groups = [fast, group_blocks(Group::Repeated), other];
        for mut blocks in groups.into_iter().flatten() {
            // Two incomplete blocks next to each other make a complete one.
            if let Some(block) = blocks.iter_mut().find(|block| block.size <= 4) {
                block.location = if ends_with_incomplete_block {
                    -1.0
                } else {
                    MAX_FIELD_NUMBER
                };
                ends_with_incomplete_block = !ends_with_incomplete_block;
            } else if !blocks.is_empty() {
                ends_with_incomplete_block = false;
            }
            sort_by_location(&mut blocks);
            order.extend(blocks.into_iter().flat_map(|block| block.fields));
        }

        let with_hasbit = order.iter().copied();
        let hasbits = with_hasbit.enumerate().map(|(index, id)| (id, index));
        FieldLayout {
            hasbits: hasbits.collect(),
            order,
        }
    }
}
