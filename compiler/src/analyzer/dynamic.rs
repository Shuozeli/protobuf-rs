//! Messages of types that are only known at run time.

use crate::schema::wire::{encode_length_delimited, encode_varint, DecodeError, Reader};
use crate::schema::{FieldType, UnknownFieldSet, UnknownValue};
use std::collections::BTreeMap;

use crate::analyzer::builder::implicit_default;
use crate::analyzer::pool::*;

#[derive(Debug, Clone, PartialEq)]
pub enum Value {
    Int32(i32),
    Int64(i64),
    Uint32(u32),
    Uint64(u64),
    Double(f64),
    Float(f32),
    Bool(bool),
    Enum(i32),
    String(Vec<u8>),
    Message(DynamicMessage),
}

#[derive(Debug, Clone, PartialEq)]
pub struct FieldValues {
    pub field: FieldId,
    /// One value for a singular field.
    pub values: Vec<Value>,
}

/// A message whose type is an element of a [`DescriptorPool`]. All methods
/// that take a pool need the one the type belongs to.
#[derive(Debug, Clone, PartialEq)]
pub struct DynamicMessage {
    pub message_type: MessageId,
    fields: BTreeMap<i32, FieldValues>,
    pub unknown_fields: UnknownFieldSet,
}

fn is_zero(value: &Value) -> bool {
    match value {
        Value::Int32(v) | Value::Enum(v) => *v == 0,
        Value::Int64(v) => *v == 0,
        Value::Uint32(v) => *v == 0,
        Value::Uint64(v) => *v == 0,
        Value::Double(v) => v.to_bits() == 0,
        Value::Float(v) => v.to_bits() == 0,
        Value::Bool(v) => !*v,
        Value::String(v) => v.is_empty(),
        Value::Message(_) => false,
    }
}

impl DynamicMessage {
    pub fn new(message_type: MessageId) -> Self {
        Self {
            message_type,
            fields: BTreeMap::new(),
            unknown_fields: UnknownFieldSet::default(),
        }
    }

    pub fn from_bytes(
        pool: &DescriptorPool,
        message_type: MessageId,
        bytes: &[u8],
    ) -> Result<Self, DecodeError> {
        let mut message = Self::new(message_type);
        message.merge_bytes(pool, bytes)?;
        Ok(message)
    }

    pub fn has(&self, pool: &DescriptorPool, field: FieldId) -> bool {
        let values = self.fields.get(&pool[field].number);
        values.is_some_and(|f| is_present(pool, f))
    }

    pub fn get(&self, pool: &DescriptorPool, field: FieldId) -> Option<&Value> {
        self.fields.get(&pool[field].number)?.values.first()
    }

    /// Fields that are set, by number.
    pub fn present_fields<'a>(
        &'a self,
        pool: &'a DescriptorPool,
    ) -> impl Iterator<Item = &'a FieldValues> {
        self.fields.values().filter(|f| is_present(pool, f))
    }

    pub fn present_fields_mut(&mut self) -> impl Iterator<Item = &mut FieldValues> {
        self.fields.values_mut()
    }

    pub fn remove(&mut self, number: i32) {
        self.fields.remove(&number);
    }

    /// Adds to a repeated field, or replaces the value of a singular one.
    pub fn put(&mut self, pool: &DescriptorPool, field: FieldId, value: Value) {
        let node = &pool[field];
        if let Some(oneof) = node.containing_oneof {
            for other in pool[oneof].fields.iter().filter(|other| **other != field) {
                self.fields.remove(&pool[*other].number);
            }
        }
        let slot = self.fields.entry(node.number).or_insert(FieldValues {
            field,
            values: Vec::new(),
        });
        if !node.is_repeated() {
            slot.values.clear();
        }
        slot.values.push(value);
    }

    /// Value of a field of a map entry, which may have been left out.
    pub fn map_entry_value(&self, pool: &DescriptorPool, field: FieldId) -> Value {
        if let Some(value) = self.get(pool, field) {
            return value.clone();
        }
        let node = &pool[field];
        match implicit_default(node.kind()) {
            DefaultValue::Int32(v) => Value::Int32(v),
            DefaultValue::Int64(v) => Value::Int64(v),
            DefaultValue::Uint32(v) => Value::Uint32(v),
            DefaultValue::Uint64(v) => Value::Uint64(v),
            DefaultValue::Double(v) => Value::Double(v),
            DefaultValue::Float(v) => Value::Float(v),
            DefaultValue::Bool(v) => Value::Bool(v),
            DefaultValue::String(v) => Value::String(v),
            DefaultValue::Enum(v) => Value::Enum(pool[v].number),
            DefaultValue::Unset => match (node.message_type, node.enum_type) {
                (Some(message), _) => Value::Message(Self::new(message)),
                (None, Some(id)) => {
                    let first = pool[id].values.first();
                    Value::Enum(first.map_or(0, |v| pool[*v].number))
                }
                (None, None) => Value::Int32(0),
            },
        }
    }

    /// Paths of required fields without a value.
    pub fn missing_required_fields(&self, pool: &DescriptorPool) -> Vec<String> {
        let mut missing = Vec::new();
        self.collect_missing(pool, "", &mut missing);
        missing
    }

    fn collect_missing(&self, pool: &DescriptorPool, prefix: &str, missing: &mut Vec<String>) {
        for id in &pool[self.message_type].fields {
            if pool[*id].is_required() && !self.has(pool, *id) {
                missing.push(format!("{prefix}{}", pool[*id].name));
            }
        }
        for field in self.present_fields(pool) {
            let node = &pool[field.field];
            let name = if node.is_extension {
                format!("({})", node.full_name)
            } else {
                node.name.clone()
            };
            for (i, value) in field.values.iter().enumerate() {
                let Value::Message(message) = value else {
                    continue;
                };
                let index = if node.is_repeated() {
                    format!("[{i}]")
                } else {
                    String::new()
                };
                message.collect_missing(pool, &format!("{prefix}{name}{index}."), missing);
            }
        }
    }

    /// Full names of string fields that must be UTF-8 but are not.
    pub fn invalid_utf8_fields(&self, pool: &DescriptorPool) -> Vec<String> {
        let mut invalid = Vec::new();
        for field in self.present_fields(pool) {
            let node = &pool[field.field];
            for value in &field.values {
                match value {
                    Value::Message(message) => invalid.extend(message.invalid_utf8_fields(pool)),
                    Value::String(bytes)
                        if node.requires_utf8_validation()
                            && std::str::from_utf8(bytes).is_err() =>
                    {
                        invalid.push(node.full_name.clone());
                    }
                    _ => {}
                }
            }
        }
        invalid
    }

    /// Puts the entries of all maps in the order of their keys.
    pub fn sort_maps(&mut self, pool: &DescriptorPool) {
        for field in self.fields.values_mut() {
            for value in &mut field.values {
                if let Value::Message(message) = value {
                    message.sort_maps(pool);
                }
            }
            if pool.is_map(field.field) {
                field
                    .values
                    .sort_by_cached_key(|value| map_key(pool, value));
            }
        }
    }

    // Decoding.

    pub fn merge_bytes(&mut self, pool: &DescriptorPool, bytes: &[u8]) -> Result<(), DecodeError> {
        let mut reader = Reader::new(bytes);
        while let Some(field) = reader.next_field()? {
            self.merge_wire_field(pool, field.number, field.value)?;
        }
        Ok(())
    }

    fn merge_group(
        &mut self,
        pool: &DescriptorPool,
        group: UnknownFieldSet,
    ) -> Result<(), DecodeError> {
        for field in group.fields {
            self.merge_wire_field(pool, field.number, field.value)?;
        }
        Ok(())
    }

    fn merge_wire_field(
        &mut self,
        pool: &DescriptorPool,
        number: u32,
        value: UnknownValue,
    ) -> Result<(), DecodeError> {
        if number == 1 && pool.is_message_set(self.message_type) {
            if let UnknownValue::Group(item) = &value {
                return self.merge_message_set_item(pool, item);
            }
        }
        let found = pool
            .find_field_by_number(self.message_type, number as i32)
            .or_else(|| pool.find_extension_by_number(self.message_type, number as i32));
        let Some(id) = found else {
            self.unknown_fields.push(number, value);
            return Ok(());
        };
        let field = &pool[id];
        match (value, field.kind()) {
            (UnknownValue::LengthDelimited(bytes), FieldType::Message) => {
                self.message_slot(pool, id).merge_bytes(pool, &bytes)?;
            }
            (UnknownValue::Group(group), FieldType::Group) => {
                self.message_slot(pool, id).merge_group(pool, group)?;
            }
            (UnknownValue::LengthDelimited(bytes), _) if field.is_packable() => {
                let mut reader = Reader::new(&bytes);
                while !reader.is_at_end() {
                    let element = match field.kind().wire_type() as u32 {
                        0 => UnknownValue::Varint(reader.varint()?),
                        1 => UnknownValue::Fixed64(reader.fixed64()?),
                        _ => UnknownValue::Fixed32(reader.fixed32()?),
                    };
                    self.put_scalar(pool, id, element);
                }
            }
            (value, _) => self.put_scalar(pool, id, value),
        }
        Ok(())
    }

    fn put_scalar(&mut self, pool: &DescriptorPool, id: FieldId, value: UnknownValue) {
        let decoded = decode_scalar(pool[id].kind(), &value);
        let is_known = match (&decoded, pool[id].enum_type) {
            (Some(Value::Enum(number)), Some(enum_type)) => {
                !pool.is_enum_field_closed(id)
                    || pool.find_enum_value_by_number(enum_type, *number).is_some()
            }
            _ => true,
        };
        match decoded.filter(|_| is_known) {
            Some(decoded) => self.put(pool, id, decoded),
            None => self.unknown_fields.push(pool[id].number as u32, value),
        }
    }

    /// The message to read a message field into: a new element of a repeated
    /// field, or the existing value of a singular one.
    pub fn message_slot(&mut self, pool: &DescriptorPool, id: FieldId) -> &mut DynamicMessage {
        let node = &pool[id];
        let message_type = node.message_type.unwrap_or(self.message_type);
        if node.is_repeated() || self.get(pool, id).is_none() {
            self.put(pool, id, Value::Message(Self::new(message_type)));
        }
        let values = self.fields.get_mut(&node.number).map(|f| &mut f.values);
        match values.and_then(|v| v.last_mut()) {
            Some(Value::Message(message)) => message,
            _ => unreachable!("message fields only hold messages"),
        }
    }

    fn merge_message_set_item(
        &mut self,
        pool: &DescriptorPool,
        item: &UnknownFieldSet,
    ) -> Result<(), DecodeError> {
        let mut type_id = None;
        let mut payload = Vec::new();
        for field in &item.fields {
            match (field.number, &field.value) {
                (2, UnknownValue::Varint(id)) => type_id = Some(*id as u32),
                (3, UnknownValue::LengthDelimited(bytes)) => payload.extend_from_slice(bytes),
                _ => {}
            }
        }
        let Some(number) = type_id else {
            return Ok(());
        };
        match pool.find_extension_by_number(self.message_type, number as i32) {
            Some(id) => self.message_slot(pool, id).merge_bytes(pool, &payload),
            None => {
                let value = UnknownValue::LengthDelimited(payload);
                self.unknown_fields.push(number, value);
                Ok(())
            }
        }
    }

    // Encoding.

    pub fn to_bytes(&self, pool: &DescriptorPool) -> Vec<u8> {
        let mut out = Vec::new();
        self.encode(pool, &mut out);
        out
    }

    pub fn encode(&self, pool: &DescriptorPool, out: &mut Vec<u8>) {
        if pool.is_map_entry(self.message_type) {
            for id in &pool[self.message_type].fields {
                encode_field(pool, *id, &self.map_entry_value(pool, *id), out);
            }
            self.unknown_fields.encode(out);
            return;
        }
        let is_message_set = pool.is_message_set(self.message_type);
        for field in self.present_fields(pool) {
            let node = &pool[field.field];
            if node.is_packed() {
                let mut packed = Vec::new();
                for value in &field.values {
                    encode_scalar(node.kind(), value, &mut packed);
                }
                encode_length_delimited(node.number as u32, &packed, out);
            } else {
                for value in &field.values {
                    match value {
                        Value::Message(message) if is_message_set && node.is_extension => {
                            encode_message_set_item(node.number, &message.to_bytes(pool), out);
                        }
                        _ => encode_field(pool, field.field, value, out),
                    }
                }
            }
        }
        if is_message_set {
            for field in &self.unknown_fields.fields {
                if let UnknownValue::LengthDelimited(bytes) = &field.value {
                    encode_message_set_item(field.number as i32, bytes, out);
                }
            }
        } else {
            self.unknown_fields.encode(out);
        }
    }
}

/// Key of a map entry, for sorting.
#[derive(PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum MapKey {
    Integer(i128),
    String(Vec<u8>),
}

pub(crate) fn map_key(pool: &DescriptorPool, entry: &Value) -> MapKey {
    let Value::Message(entry) = entry else {
        return MapKey::Integer(0);
    };
    match entry.map_entry_value(pool, pool[entry.message_type].fields[0]) {
        Value::Bool(v) => MapKey::Integer(i128::from(v)),
        Value::Int32(v) => MapKey::Integer(i128::from(v)),
        Value::Int64(v) => MapKey::Integer(i128::from(v)),
        Value::Uint32(v) => MapKey::Integer(i128::from(v)),
        Value::Uint64(v) => MapKey::Integer(i128::from(v)),
        Value::String(v) => MapKey::String(v),
        Value::Double(_) | Value::Float(_) | Value::Enum(_) | Value::Message(_) => {
            MapKey::Integer(0)
        }
    }
}

fn is_present(pool: &DescriptorPool, field: &FieldValues) -> bool {
    match field.values.as_slice() {
        [] => false,
        [value] => {
            let node = &pool[field.field];
            node.is_repeated() || node.has_presence() || !is_zero(value)
        }
        _ => true,
    }
}

fn encode_message_set_item(number: i32, bytes: &[u8], out: &mut Vec<u8>) {
    let mut item = UnknownFieldSet::default();
    item.push(2, UnknownValue::Varint(number as u32 as u64));
    item.push(3, UnknownValue::LengthDelimited(bytes.to_vec()));
    let mut set = UnknownFieldSet::default();
    set.push(1, UnknownValue::Group(item));
    set.encode(out);
}

fn decode_scalar(field_type: FieldType, value: &UnknownValue) -> Option<Value> {
    let zigzag = |v: u64| (v >> 1) as i64 ^ -((v & 1) as i64);
    Some(match (field_type, value) {
        (FieldType::Double, UnknownValue::Fixed64(v)) => Value::Double(f64::from_bits(*v)),
        (FieldType::Fixed64, UnknownValue::Fixed64(v)) => Value::Uint64(*v),
        (FieldType::Sfixed64, UnknownValue::Fixed64(v)) => Value::Int64(*v as i64),
        (FieldType::Float, UnknownValue::Fixed32(v)) => Value::Float(f32::from_bits(*v)),
        (FieldType::Fixed32, UnknownValue::Fixed32(v)) => Value::Uint32(*v),
        (FieldType::Sfixed32, UnknownValue::Fixed32(v)) => Value::Int32(*v as i32),
        (FieldType::Int64, UnknownValue::Varint(v)) => Value::Int64(*v as i64),
        (FieldType::Uint64, UnknownValue::Varint(v)) => Value::Uint64(*v),
        (FieldType::Int32, UnknownValue::Varint(v)) => Value::Int32(*v as i32),
        (FieldType::Uint32, UnknownValue::Varint(v)) => Value::Uint32(*v as u32),
        (FieldType::Sint32, UnknownValue::Varint(v)) => {
            Value::Int32(zigzag(u64::from(*v as u32)) as i32)
        }
        (FieldType::Sint64, UnknownValue::Varint(v)) => Value::Int64(zigzag(*v)),
        (FieldType::Bool, UnknownValue::Varint(v)) => Value::Bool(*v != 0),
        (FieldType::Enum, UnknownValue::Varint(v)) => Value::Enum(*v as i32),
        (FieldType::String | FieldType::Bytes, UnknownValue::LengthDelimited(v)) => {
            Value::String(v.clone())
        }
        _ => return None,
    })
}

/// Writes a value without its tag.
fn encode_scalar(field_type: FieldType, value: &Value, out: &mut Vec<u8>) {
    match value {
        Value::Int32(v) => match field_type {
            FieldType::Sfixed32 => out.extend_from_slice(&v.to_le_bytes()),
            FieldType::Sint32 => encode_varint(u64::from(((v << 1) ^ (v >> 31)) as u32), out),
            _ => encode_varint(i64::from(*v) as u64, out),
        },
        Value::Int64(v) => match field_type {
            FieldType::Sfixed64 => out.extend_from_slice(&v.to_le_bytes()),
            FieldType::Sint64 => encode_varint(((v << 1) ^ (v >> 63)) as u64, out),
            _ => encode_varint(*v as u64, out),
        },
        Value::Uint32(v) => match field_type {
            FieldType::Fixed32 => out.extend_from_slice(&v.to_le_bytes()),
            _ => encode_varint(u64::from(*v), out),
        },
        Value::Uint64(v) => match field_type {
            FieldType::Fixed64 => out.extend_from_slice(&v.to_le_bytes()),
            _ => encode_varint(*v, out),
        },
        Value::Double(v) => out.extend_from_slice(&v.to_bits().to_le_bytes()),
        Value::Float(v) => out.extend_from_slice(&v.to_bits().to_le_bytes()),
        Value::Bool(v) => out.push(u8::from(*v)),
        Value::Enum(v) => encode_varint(i64::from(*v) as u64, out),
        Value::String(v) => {
            encode_varint(v.len() as u64, out);
            out.extend_from_slice(v);
        }
        Value::Message(_) => {}
    }
}

fn encode_field(pool: &DescriptorPool, id: FieldId, value: &Value, out: &mut Vec<u8>) {
    let node = &pool[id];
    let number = node.number as u32;
    match value {
        Value::Message(message) if node.kind() == FieldType::Group => {
            encode_varint(u64::from(number << 3 | 3), out);
            message.encode(pool, out);
            encode_varint(u64::from(number << 3 | 4), out);
        }
        Value::Message(message) => {
            encode_length_delimited(number, &message.to_bytes(pool), out);
        }
        _ => {
            encode_varint(u64::from(number << 3 | node.kind().wire_type() as u32), out);
            encode_scalar(node.kind(), value, out);
        }
    }
}
