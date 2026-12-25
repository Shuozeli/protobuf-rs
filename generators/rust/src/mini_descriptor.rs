//! Compact descriptions of messages and enums, which the upb runtime builds
//! its tables from.

use protoc_rs_analyzer::pool::{DescriptorPool, EnumId, Field, FieldId, MessageId, ValueKind};
use protoc_rs_schema::FieldType;

/// Digits of the encoding, all of which can be written in string literals
/// without escapes.
const BASE92: &[u8; 92] =
    b" !#$%&()*+,-./0123456789:;<=>?@ABCDEFGHIJKLMNOPQRSTUVWXYZ[]^_`abcdefghijklmnopqrstuvwxyz{|}~";

const ENUM_VERSION: char = '!';
const MAP_VERSION: char = '%';
const MESSAGE_VERSION: char = '$';
const MESSAGE_SET_VERSION: char = '&';

const FIRST_ONEOF: char = '^';
const NEXT_ONEOF: char = '~';
const NEXT_ONEOF_FIELD: char = '|';

/// A range of digits for numbers of a kind.
#[derive(Clone, Copy)]
struct Digits {
    first: char,
    bits: u32,
}

const MODIFIER: Digits = Digits {
    first: 'L',
    bits: 4,
};
const SKIP: Digits = Digits {
    first: '_',
    bits: 5,
};
const ONEOF_FIELD: Digits = Digits {
    first: ' ',
    bits: 6,
};

const MESSAGE_VALIDATES_UTF8: u32 = 1 << 0;
const MESSAGE_IS_PACKED: u32 = 1 << 1;
const MESSAGE_IS_EXTENDABLE: u32 = 1 << 2;

const FIELD_FLIPS_PACKED: u32 = 1 << 0;
const FIELD_IS_REQUIRED: u32 = 1 << 1;
const FIELD_IS_IMPLICIT: u32 = 1 << 2;
const FIELD_FLIPS_UTF8: u32 = 1 << 3;

const CLOSED_ENUM: usize = 18;
const REPEATED: usize = 20;

#[derive(Default)]
struct Encoder {
    out: String,
    message_modifiers: u32,
    last_field_number: u32,
}

impl Encoder {
    fn new(version: char) -> Self {
        Self {
            out: version.to_string(),
            ..Default::default()
        }
    }

    fn push_digit(&mut self, value: usize) {
        self.out.push(char::from(BASE92[value]));
    }

    /// Writes the lowest bits first.
    fn push_number(&mut self, mut value: u32, digits: Digits) {
        let first = BASE92.iter().position(|c| char::from(*c) == digits.first);
        let first = first.unwrap_or(0);
        let mask = (1 << digits.bits) - 1;
        loop {
            self.push_digit(first + (value & mask) as usize);
            value >>= digits.bits;
            if value == 0 {
                return;
            }
        }
    }

    fn push_modifiers(&mut self, modifiers: u32) {
        if modifiers != 0 {
            self.push_number(modifiers, MODIFIER);
        }
    }

    fn push_field(&mut self, pool: &DescriptorPool, field: &Field) {
        let number = field.number as u32;
        let skipped = number - self.last_field_number;
        if skipped != 1 {
            self.push_number(skipped, SKIP);
        }
        self.last_field_number = number;

        let mut encoded_type = encoded_type(field.kind());
        if is_closed_enum(pool, field) {
            encoded_type = CLOSED_ENUM;
        }
        if field.is_repeated() {
            encoded_type += REPEATED;
        }
        self.push_digit(encoded_type);

        let has = |modifier: u32| self.message_modifiers & modifier != 0;
        let mut modifiers = 0;
        if field.is_packable() && field.is_packed() != has(MESSAGE_IS_PACKED) {
            modifiers |= FIELD_FLIPS_PACKED;
        }
        if field.kind() == FieldType::String
            && field.requires_utf8_validation() != has(MESSAGE_VALIDATES_UTF8)
        {
            modifiers |= FIELD_FLIPS_UTF8;
        }
        if !field.is_repeated() {
            if field.is_required() {
                modifiers |= FIELD_IS_REQUIRED;
            } else if !field.has_presence() {
                modifiers |= FIELD_IS_IMPLICIT;
            }
        }
        self.push_modifiers(modifiers);
    }
}

fn encoded_type(field_type: FieldType) -> usize {
    match field_type {
        FieldType::Double => 0,
        FieldType::Float => 1,
        FieldType::Fixed32 => 2,
        FieldType::Fixed64 => 3,
        FieldType::Sfixed32 => 4,
        FieldType::Sfixed64 => 5,
        FieldType::Int32 => 6,
        FieldType::Uint32 => 7,
        FieldType::Sint32 => 8,
        FieldType::Int64 => 9,
        FieldType::Uint64 => 10,
        FieldType::Sint64 => 11,
        FieldType::Enum => 12,
        FieldType::Bool => 13,
        FieldType::Bytes => 14,
        FieldType::String => 15,
        FieldType::Group => 16,
        FieldType::Message => 17,
    }
}

fn is_closed_enum(pool: &DescriptorPool, field: &Field) -> bool {
    field.enum_type.is_some_and(|id| pool[id].is_closed())
}

fn message_modifiers(pool: &DescriptorPool, message: MessageId) -> u32 {
    let fields = || pool[message].fields.iter().map(|field| &pool[*field]);
    let mut modifiers = 0;
    // The more common encoding is the default, which makes the text shorter.
    let packable = fields().filter(|field| field.is_packable()).count();
    let packed = fields().filter(|field| field.is_packed()).count();
    if packed > packable - packed {
        modifiers |= MESSAGE_IS_PACKED;
    }
    if !pool[message].fields.is_empty() && fields().all(|field| field.requires_utf8_validation()) {
        modifiers |= MESSAGE_VALIDATES_UTF8;
    }
    if !pool[message].extension_ranges.is_empty() {
        modifiers |= MESSAGE_IS_EXTENDABLE;
    }
    modifiers
}

fn fields_by_number(pool: &DescriptorPool, message: MessageId) -> Vec<FieldId> {
    let mut fields = pool[message].fields.clone();
    fields.sort_by_key(|field| pool[*field].number);
    fields
}

pub fn encode_message(pool: &DescriptorPool, message: MessageId) -> String {
    if pool.is_message_set(message) {
        return MESSAGE_SET_VERSION.to_string();
    }
    let mut encoder;
    if pool.is_map_entry(message) {
        encoder = Encoder::new(MAP_VERSION);
    } else {
        encoder = Encoder::new(MESSAGE_VERSION);
        encoder.message_modifiers = message_modifiers(pool, message);
        encoder.push_modifiers(encoder.message_modifiers);
    }
    for field in fields_by_number(pool, message) {
        encoder.push_field(pool, &pool[field]);
    }
    let oneofs = pool[message].oneofs.iter();
    for (i, oneof) in oneofs.filter(|id| !pool.is_synthetic(**id)).enumerate() {
        encoder
            .out
            .push(if i == 0 { FIRST_ONEOF } else { NEXT_ONEOF });
        for (j, field) in pool[*oneof].fields.iter().enumerate() {
            if j > 0 {
                encoder.out.push(NEXT_ONEOF_FIELD);
            }
            encoder.push_number(pool[*field].number as u32, ONEOF_FIELD);
        }
    }
    encoder.out
}

/// Encodes the numbers of a closed enum. Runs of up to five numbers become the
/// bits of a digit.
pub fn encode_enum(pool: &DescriptorPool, id: EnumId) -> String {
    const NUMBERS_PER_DIGIT: u32 = 5;
    let values = pool[id].values.iter();
    let mut numbers: Vec<u32> = values.map(|value| pool[*value].number as u32).collect();
    numbers.sort_unstable();
    numbers.dedup();

    let mut encoder = Encoder::new(ENUM_VERSION);
    let mut start = 0;
    let mut present: usize = 0;
    for number in numbers {
        if number - start >= NUMBERS_PER_DIGIT && present != 0 {
            encoder.push_digit(present);
            present = 0;
            start += NUMBERS_PER_DIGIT;
        }
        if number - start >= NUMBERS_PER_DIGIT {
            encoder.push_number(number - start, SKIP);
            start = number;
        }
        present |= 1 << (number - start);
    }
    if present != 0 {
        encoder.push_digit(present);
    }
    encoder.out
}

/// The fields whose types have tables of their own, in the order in which the
/// runtime links them: messages and closed enums.
pub fn linked_fields(pool: &DescriptorPool, message: MessageId) -> (Vec<MessageId>, Vec<EnumId>) {
    let fields = fields_by_number(pool, message);
    let messages = fields.iter().map(|field| &pool[*field]);
    let messages = messages.filter(|field| field.value_kind() == ValueKind::Message);
    let enums = fields.iter().filter_map(|field| pool[*field].enum_type);
    (
        messages.filter_map(|field| field.message_type).collect(),
        enums.filter(|id| pool[*id].is_closed()).collect(),
    )
}

/// Position of a field among the fields of its message, by number.
pub fn field_index(pool: &DescriptorPool, field: FieldId) -> usize {
    let number = pool[field].number;
    let siblings = pool[field].containing_type.map(|id| &pool[id].fields);
    let siblings = siblings.into_iter().flatten();
    siblings.filter(|id| pool[**id].number < number).count()
}

/// Name of the variable with the table of a message.
pub fn table_name(full_name: &str) -> String {
    format!(
        "{}_msg_init",
        full_name.replace('_', "_0").replace('.', "__")
    )
}
