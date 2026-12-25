//! The contents of the table that the runtime parses a message with.

use crate::analyzer::pool::{EnumId, FieldId, MessageId, ValueKind};
use crate::schema::FieldType;

use crate::languages::cpp::context::Context;
use crate::languages::cpp::field_traits::StringType;

const WIRE_TYPE_END_GROUP: u32 = 4;
const MAX_FAST_FIELDS: usize = 32;
/// Only the first word of hasbits can be updated by the fast entries.
const MAX_FAST_HASBITS: usize = 32;
/// Fields with a higher number have tags of more than two bytes.
const MAX_FAST_NUMBER: i32 = (1 << 11) - 1;
/// The most field numbers that a block may skip.
const MAX_SKIPPED_NUMBERS: u32 = 96;
const MAX_NAME_LENGTH: usize = 255;
/// Characters that fit into a `MicroString`.
const MICRO_STRING_CAPACITY: usize = 7;

/// An entry of the table that is indexed by the low bits of a tag. Entries
/// that come later here are preferred over those before them.
#[derive(Debug, Clone)]
pub enum FastEntry {
    Empty,
    /// Uses the entry in the table of all fields.
    Mini {
        /// Index into [`ParseTable::fields`].
        index: usize,
        function: &'static str,
        coded_tag: u32,
    },
    Field {
        /// Index into [`ParseTable::fields`].
        index: usize,
        function: String,
        coded_tag: u32,
        aux: usize,
    },
    /// Something other than a field, such as the end of a group.
    Other {
        function: &'static str,
        coded_tag: u32,
        tag: u32,
    },
}

impl FastEntry {
    fn rank(&self) -> usize {
        match self {
            Self::Empty => 0,
            Self::Mini { .. } => 1,
            Self::Field { .. } => 2,
            Self::Other { .. } => 3,
        }
    }

    fn is_important(&self) -> bool {
        self.rank() >= 2
    }
}

#[derive(Debug)]
pub struct FieldEntry {
    pub id: FieldId,
    pub hasbit: Option<usize>,
    /// Index into [`ParseTable::aux`] or another number, for `MicroString`.
    pub aux: usize,
    /// The constants that describe the field.
    pub type_card: String,
    /// The kind of value in the type card, as a number.
    pub kind: usize,
    checks_utf8: bool,
}

/// More information about the type of a field.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Aux {
    Nothing,
    Message(MessageId),
    WeakMessage(MessageId),
    /// The first and the last value.
    EnumRange(i32, i32),
    Enum(EnumId),
    Map(FieldId),
}

/// Field numbers from one on, without big gaps.
#[derive(Debug)]
pub struct SkipBlock {
    pub first_number: u32,
    /// For 16 numbers each, a bitmap of those without a field and the index
    /// of the first field.
    pub entries: Vec<(u16, usize)>,
}

#[derive(Debug)]
pub struct ParseTable {
    pub fallback: &'static str,
    /// Has as many entries as a power of two.
    pub fast: Vec<FastEntry>,
    /// Sorted by number.
    pub fields: Vec<FieldEntry>,
    pub aux: Vec<Aux>,
    /// A bitmap of the numbers from 1 to 32 without a field.
    pub skip_map: u32,
    pub skip_blocks: Vec<SkipBlock>,
    /// The names of the message and of the fields for messages about invalid
    /// UTF-8. The first line has the lengths. Empty if there is no use for it.
    pub names: Vec<Vec<u8>>,
}

/// The two bytes that a tag is written with, as a number.
fn coded_tag(tag: u32) -> u32 {
    let high_bits = tag & 0xFFFF_FF80;
    if high_bits == 0 {
        tag
    } else {
        tag + high_bits + 0x80
    }
}

fn fast_index(tag: u32, size: usize) -> usize {
    (tag >> 3) as usize & (size - 1)
}

fn wire_type(field_type: FieldType) -> u32 {
    match field_type {
        FieldType::Double | FieldType::Fixed64 | FieldType::Sfixed64 => 1,
        FieldType::String | FieldType::Bytes | FieldType::Message => 2,
        FieldType::Group => 3,
        FieldType::Float | FieldType::Fixed32 | FieldType::Sfixed32 => 5,
        _ => 0,
    }
}

/// Reduces the size of the table as long as no important entries collide.
fn merge_fast_entries(mut entries: Vec<FastEntry>) -> Vec<FastEntry> {
    while entries.len() > 1 {
        let upper = entries.split_off(entries.len() / 2);
        let mut pairs = entries.iter().zip(&upper);
        if pairs.any(|(a, b)| a.is_important() && b.is_important()) {
            entries.extend(upper);
            break;
        }
        for (entry, other) in entries.iter_mut().zip(upper) {
            if other.rank() > entry.rank() {
                *entry = other;
            }
        }
    }
    entries
}

impl Context<'_> {
    /// Fields of a message by number.
    pub fn fields_by_number(&self, message: MessageId) -> Vec<FieldId> {
        let mut fields = self.pool[message].fields.clone();
        fields.sort_by_key(|id| self.pool[*id].number);
        fields
    }

    fn tag(&self, field: FieldId) -> u32 {
        let node = &self.pool[field];
        let wire_type = if node.is_packed() {
            2
        } else {
            wire_type(node.kind())
        };
        (node.number as u32) << 3 | wire_type
    }

    /// The tag that ends the message, if it is a group.
    fn end_group_tag(&self, message: MessageId) -> Option<u32> {
        let parent = self.pool[message].containing_type?;
        let fields = self.pool[parent].fields.iter().map(|id| &self.pool[*id]);
        let mut groups = fields.filter(|field| field.kind() == FieldType::Group);
        let group = groups.find(|field| field.message_type == Some(message))?;
        Some((group.number as u32) << 3 | WIRE_TYPE_END_GROUP)
    }

    /// The first and last value of the enum if there are no gaps.
    fn enum_range(&self, id: EnumId) -> Option<(i32, i32)> {
        let values = self.pool[id].values.iter();
        let mut numbers: Vec<i32> = values.map(|value| self.pool[*value].number).collect();
        numbers.sort_unstable();
        numbers.dedup();
        let (first, last) = (numbers[0], numbers[numbers.len() - 1]);
        let has_no_gaps = i64::from(last) - i64::from(first) + 1 == numbers.len() as i64;
        has_no_gaps.then_some((first, last))
    }

    /// Whether the parser may store any number in the enum field.
    fn accepts_all_numbers(&self, field: FieldId) -> bool {
        let parent = self.pool[field].containing_type;
        self.keeps_unknown_enum_values(field)
            || parent.is_some_and(|parent| self.pool.is_map_entry(parent))
    }

    fn enum_aux(&self, field: FieldId) -> Option<Aux> {
        let enum_type = self.pool[field].enum_type?;
        if self.accepts_all_numbers(field) {
            return None;
        }
        Some(match self.enum_range(enum_type) {
            Some((first, last)) => Aux::EnumRange(first, last),
            None => Aux::Enum(enum_type),
        })
    }

    pub fn parse_table(
        &self,
        message: MessageId,
        ids: &[FieldId],
        hasbit: impl Fn(FieldId) -> Option<usize>,
    ) -> ParseTable {
        let node = &self.pool[message];
        let is_lite = self.is_lite(node.file);
        let fallback = if self.pool.is_map_entry(message) {
            "DiscardEverythingFallback"
        } else if node.extension_ranges.is_empty() {
            "MpUnknownFields"
        } else if is_lite {
            "GenericFallbackLite"
        } else {
            "GenericFallback"
        };
        let mut table = ParseTable {
            fallback,
            fast: Vec::new(),
            fields: Vec::new(),
            aux: Vec::new(),
            skip_map: u32::MAX,
            skip_blocks: Vec::new(),
            names: Vec::new(),
        };
        if self.pool.is_message_set(message) {
            table.fast.push(FastEntry::Other {
                function: if is_lite {
                    "MessageSetWireFormatParseLoopLite"
                } else {
                    "MessageSetWireFormatParseLoop"
                },
                coded_tag: 0,
                tag: 0,
            });
            table.aux.push(Aux::Nothing);
            return table;
        }
        self.add_field_entries(&mut table, ids, hasbit);
        table.fast = self.fast_entries(message, &table);
        self.add_skip_maps(&mut table);
        if table.fields.iter().any(|entry| entry.checks_utf8) {
            table.names = self.names(message, &table.fields);
        }
        table
    }

    fn add_field_entries(
        &self,
        table: &mut ParseTable,
        ids: &[FieldId],
        hasbit: impl Fn(FieldId) -> Option<usize>,
    ) {
        // The messages come first.
        let is_message = |id: &FieldId| {
            let kind = self.pool[*id].value_kind();
            kind == ValueKind::Message && !self.pool.is_map(*id) && !self.is_implicit_weak(*id)
        };
        for id in ids.iter().filter(|id| is_message(id)) {
            let message = self.pool[*id].message_type;
            table.aux.extend(message.map(Aux::Message));
        }
        let mut message_index = 0;
        for id in ids {
            let mut aux = 0;
            if is_message(id) {
                aux = message_index;
                message_index += 1;
            } else if self.is_micro_string(*id) {
                aux = MICRO_STRING_CAPACITY;
            } else {
                let more = self.other_aux(*id);
                if !more.is_empty() {
                    aux = table.aux.len();
                    table.aux.extend(more);
                }
            }
            let hasbit = hasbit(*id);
            let (type_card, kind) = self.type_card(*id, hasbit.is_some());
            table.fields.push(FieldEntry {
                id: *id,
                hasbit,
                aux,
                type_card,
                kind,
                checks_utf8: self.checks_utf8(*id),
            });
        }
    }

    fn other_aux(&self, field: FieldId) -> Vec<Aux> {
        let node = &self.pool[field];
        let Some(message) = node.message_type else {
            return self.enum_aux(field).into_iter().collect();
        };
        if !self.pool.is_map(field) {
            return vec![Aux::WeakMessage(message)];
        }
        let value = self.pool[message].fields[1];
        let value_node = &self.pool[value];
        let mut out = vec![Aux::Map(field)];
        out.extend(value_node.message_type.map(Aux::Message));
        let closed = value_node.enum_type;
        let closed = closed.filter(|_| !self.keeps_unknown_enum_values(value));
        out.extend(closed.map(Aux::Enum));
        out
    }

    /// Constants that describe the type of a field, and its kind of value.
    fn type_card(&self, field: FieldId, has_hasbit: bool) -> (String, usize) {
        let node = &self.pool[field];
        let cardinality = if node.is_repeated() {
            "Repeated"
        } else if has_hasbit {
            "Optional"
        } else if self.real_oneof(field).is_some() {
            "Oneof"
        } else {
            "Singular"
        };
        let (number_type, number_kind) = match node.kind() {
            FieldType::Double => ("Double", 3),
            FieldType::Float => ("Float", 3),
            FieldType::Int64 => ("Int64", 1),
            FieldType::Uint64 => ("UInt64", 1),
            FieldType::Int32 => ("Int32", 1),
            FieldType::Fixed64 => ("Fixed64", 3),
            FieldType::Fixed32 => ("Fixed32", 3),
            FieldType::Bool => ("Bool", 1),
            FieldType::Uint32 => ("UInt32", 1),
            FieldType::Enum => match self.enum_aux(field) {
                None => ("OpenEnum", 1),
                Some(Aux::EnumRange(..)) => ("EnumRange", 1),
                Some(_) => ("Enum", 1),
            },
            FieldType::Sfixed32 => ("SFixed32", 3),
            FieldType::Sfixed64 => ("SFixed64", 3),
            FieldType::Sint32 => ("SInt32", 1),
            FieldType::Sint64 => ("SInt64", 1),
            FieldType::String | FieldType::Bytes => {
                let checked = self.is_strict_utf8_string(field);
                let text = if checked { "Utf8String" } else { "Bytes" };
                let storage = if self.is_cord(field) {
                    "Cord"
                } else if node.is_repeated() {
                    "SString"
                } else if self.is_micro_string(field) {
                    "MString"
                } else {
                    "AString"
                };
                let card =
                    format!("::_fl::kFc{cardinality} | ::_fl::k{text} | ::_fl::kRep{storage}");
                return (card, 5);
            }
            FieldType::Message if self.pool.is_map(field) => ("Map", 7),
            FieldType::Message | FieldType::Group => {
                let group = if node.kind() == FieldType::Group {
                    " | ::_fl::kRepGroup"
                } else {
                    ""
                };
                let access = if self.is_implicit_weak(field) {
                    "WeakPtr"
                } else {
                    "ClassData"
                };
                let card = format!(
                    "::_fl::kFc{cardinality} | ::_fl::kMessage{group} | ::_fl::kTv{access}"
                );
                return (card, 6);
            }
        };
        if node.is_packed() {
            let card = format!("::_fl::kFc{cardinality} | ::_fl::kPacked{number_type}");
            return (card, number_kind + 1);
        }
        let card = format!("::_fl::kFc{cardinality} | ::_fl::k{number_type}");
        (card, number_kind)
    }

    /// Whether the type of the field allows an entry in the fast table.
    pub fn has_fast_type(&self, field: FieldId) -> bool {
        !self.pool.is_map(field)
            && self.real_oneof(field).is_none()
            && self.pool[field].number <= MAX_FAST_NUMBER
    }

    /// The function of the runtime that parses a field with a short tag, and
    /// its argument.
    fn fast_function(&self, entry: &FieldEntry) -> (String, usize) {
        let node = &self.pool[entry.id];
        let mut aux = entry.aux;
        let name = match node.kind() {
            FieldType::Bool => "V8",
            FieldType::Int32 | FieldType::Uint32 => "V32",
            FieldType::Sint32 => "Z32",
            FieldType::Int64 | FieldType::Uint64 => "V64",
            FieldType::Sint64 => "Z64",
            FieldType::Float | FieldType::Fixed32 | FieldType::Sfixed32 => "F32",
            FieldType::Double | FieldType::Fixed64 | FieldType::Sfixed64 => "F64",
            FieldType::Enum => match self.enum_aux(entry.id) {
                None => "V32",
                Some(Aux::EnumRange(first @ (0 | 1), last)) if last <= 127 => {
                    aux = last as usize;
                    if first == 0 {
                        "Er0"
                    } else {
                        "Er1"
                    }
                }
                Some(Aux::EnumRange(..)) => "Er",
                Some(_) => "Ev",
            },
            FieldType::String | FieldType::Bytes => {
                let is_cord = self.string_type(entry.id) == Some(StringType::Cord);
                match (entry.checks_utf8, is_cord) {
                    (true, true) => "Uc",
                    (false, true) => "Bc",
                    (true, false) if self.is_micro_string(entry.id) => "Um",
                    (false, false) if self.is_micro_string(entry.id) => "Bm",
                    (true, false) => "U",
                    (false, false) => "B",
                }
            }
            FieldType::Message => "Mc",
            FieldType::Group => "Gc",
        };
        let cardinality = if node.is_packed() {
            "P"
        } else if node.is_repeated() {
            "R"
        } else {
            "S"
        };
        let tag_size = if node.number < 16 { 1 } else { 2 };
        (format!("Fast{name}{cardinality}{tag_size}"), aux)
    }

    fn fast_entries(&self, message: MessageId, table: &ParseTable) -> Vec<FastEntry> {
        let end_group_tag = self.end_group_tag(message);
        let size = match end_group_tag {
            Some(_) => MAX_FAST_FIELDS,
            None => MAX_FAST_FIELDS.min((table.fields.len() + 1).next_power_of_two()),
        };
        let mut entries = vec![FastEntry::Empty; size];
        if let Some(tag) = end_group_tag.filter(|tag| tag >> 14 == 0) {
            let coded_tag = coded_tag(tag);
            entries[fast_index(coded_tag, size)] = FastEntry::Other {
                function: if tag < 128 { "FastEndG1" } else { "FastEndG2" },
                coded_tag,
                tag,
            };
        }
        for (index, field) in table.fields.iter().enumerate() {
            let number = self.pool[field.id].number;
            if number > MAX_FAST_NUMBER {
                continue;
            }
            let coded_tag = coded_tag(self.tag(field.id));
            let is_eligible = self.has_fast_type(field.id)
                && !self.is_implicit_weak(field.id)
                && field.hasbit.is_none_or(|index| index < MAX_FAST_HASBITS)
                && field.aux <= usize::from(u8::MAX);
            let entry = if is_eligible {
                let (function, aux) = self.fast_function(field);
                FastEntry::Field {
                    index,
                    function,
                    coded_tag,
                    aux,
                }
            } else {
                FastEntry::Mini {
                    index,
                    function: if number < 16 {
                        "FastMiniParse1"
                    } else {
                        "FastMiniParse2"
                    },
                    coded_tag,
                }
            };
            let old = &mut entries[fast_index(coded_tag, size)];
            if entry.rank() > old.rank() {
                *old = entry;
            }
        }
        merge_fast_entries(entries)
    }

    fn add_skip_maps(&self, table: &mut ParseTable) {
        let mut last_start = 0;
        for (index, entry) in table.fields.iter().enumerate() {
            let number = self.pool[entry.id].number as u32;
            if number <= 32 {
                table.skip_map -= 1 << (number - 1);
                continue;
            }
            let blocks = &mut table.skip_blocks;
            let fits = |block: &SkipBlock| {
                number - last_start <= MAX_SKIPPED_NUMBERS
                    && (number - block.first_number) / 16 < 0xFFFF
            };
            if !blocks.last().is_some_and(fits) {
                blocks.push(SkipBlock {
                    first_number: number,
                    entries: Vec::new(),
                });
            }
            if let Some(block) = blocks.last_mut() {
                let position = number - block.first_number;
                let entry_index = (position / 16) as usize;
                while block.entries.len() <= entry_index {
                    block.entries.push((0xFFFF, index));
                }
                block.entries[entry_index].0 -= 1 << (position % 16);
                last_start = number - position % 16;
            }
        }
    }

    fn names(&self, message: MessageId, fields: &[FieldEntry]) -> Vec<Vec<u8>> {
        let mut message_name = self.pool[message].full_name.as_bytes().to_vec();
        let message_size = message_name.len().min(MAX_NAME_LENGTH);
        if message_name.len() > MAX_NAME_LENGTH {
            let half = (MAX_NAME_LENGTH - 3) / 2;
            let end = message_name.split_off(message_name.len() - half);
            message_name.truncate(half);
            message_name.extend_from_slice(b"...");
            message_name.extend(end);
        }
        let mut sizes = vec![message_size as u8];
        let mut names = vec![message_name];
        for entry in fields {
            let name = if entry.checks_utf8 {
                self.pool[entry.id].name.as_bytes()
            } else {
                &[]
            };
            sizes.push(name.len() as u8);
            if !name.is_empty() {
                names.push(name.to_vec());
            }
        }
        sizes.resize(sizes.len().next_multiple_of(8), 0);
        names.insert(0, sizes);
        names
    }
}
