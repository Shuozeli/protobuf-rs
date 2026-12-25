//! Reads and writes the fields of messages.
//!
//! The functions are for generated code, which only decides which field goes
//! where.

#[cfg(not(feature = "std"))]
use alloc::{collections::BTreeMap, vec::Vec};
#[cfg(feature = "std")]
use std::collections::BTreeMap;

use crate::codec::{Codec, Decode, Implicit};
use crate::error::DecodeError;
use crate::message::DecodeOptions;
use crate::message_field::{DefaultInstance, MessageField};
use crate::unknown_fields::{self, UnknownField, UnknownFieldData, UnknownFields};
use crate::wire::{self, WireType};

/// Bytes that were consumed.
type Merged = Result<usize, DecodeError>;

/// A field of the input whose tag was read.
pub struct Field<'a, 'm> {
    pub number: u32,
    pub wire_type: WireType,
    /// Starts after the tag.
    pub buf: &'a [u8],
    pub options: &'m DecodeOptions,
    /// Where to keep what the schema does not know, if anywhere.
    pub unknown: Option<&'m mut UnknownFields>,
}

impl<'a> Field<'a, '_> {
    /// Keeps a field that the schema does not have, or that has another type.
    #[cold]
    pub fn unknown(self) -> Merged {
        let limit = self.options.recursion_limit;
        let Some(fields) = self.unknown else {
            return wire::skip_field(self.buf, self.number, self.wire_type, limit);
        };
        let (field, consumed) =
            unknown_fields::decode_unknown_field(self.buf, self.number, self.wire_type, limit)?;
        fields.push(field);
        Ok(consumed)
    }

    #[inline]
    fn read<C: Decode<'a>>(&self) -> Result<(C::Value, usize), DecodeError> {
        let mut value = C::Value::default();
        let consumed = C::merge(&mut value, self.number, self.buf, self.options)?;
        Ok((value, consumed))
    }

    /// A field that does not say whether it is set.
    #[inline]
    pub fn implicit<C: Decode<'a>>(self, target: &mut C::Value) -> Merged {
        if self.wire_type != C::WIRE_TYPE {
            return self.unknown();
        }
        let (value, consumed) = self.read::<C>()?;
        if !C::is_known(&value) {
            return self.unknown();
        }
        *target = value;
        Ok(consumed)
    }

    /// A field that says whether it is set.
    #[inline]
    pub fn optional<C: Decode<'a>>(self, target: &mut Option<C::Value>) -> Merged {
        self.one_of::<C, _>(target, Some, |value| value)
    }

    /// A message in a [`MessageField`].
    #[inline]
    pub fn message<C>(self, target: &mut MessageField<C::Value>) -> Merged
    where
        C: Decode<'a>,
        C::Value: DefaultInstance + 'static,
    {
        if self.wire_type != C::WIRE_TYPE {
            return self.unknown();
        }
        let message = target.get_or_insert_default();
        C::merge(message, self.number, self.buf, self.options)
    }

    /// A field of a oneof. `unwrap` returns the value if this field is set.
    #[inline]
    pub fn one_of<C: Decode<'a>, O>(
        self,
        target: &mut Option<O>,
        unwrap: impl FnOnce(O) -> Option<C::Value>,
        wrap: impl FnOnce(C::Value) -> O,
    ) -> Merged {
        if self.wire_type != C::WIRE_TYPE {
            return self.unknown();
        }
        let (value, consumed) = if C::MERGES {
            let mut value = target.take().and_then(unwrap).unwrap_or_default();
            let consumed = C::merge(&mut value, self.number, self.buf, self.options)?;
            (value, consumed)
        } else {
            self.read::<C>()?
        };
        if !C::is_known(&value) {
            return self.unknown();
        }
        *target = Some(wrap(value));
        Ok(consumed)
    }

    /// A value of a repeated field, or many in the packed format.
    #[inline]
    pub fn repeated<C: Decode<'a>>(self, target: &mut Vec<C::Value>) -> Merged {
        if self.wire_type == C::WIRE_TYPE {
            if C::MERGES {
                // Messages can be large, so they are read where they stay.
                target.push(C::Value::default());
                let last = target.len() - 1;
                return C::merge(&mut target[last], self.number, self.buf, self.options);
            }
            let (value, consumed) = self.read::<C>()?;
            if !C::is_known(&value) {
                return self.unknown();
            }
            target.push(value);
            return Ok(consumed);
        }
        if !C::PACKABLE || self.wire_type != WireType::LengthDelimited {
            return self.unknown();
        }
        let (content, consumed) = wire::decode_length_delimited(self.buf)?;
        match C::WIRE_TYPE {
            WireType::Fixed32 => target.reserve(content.len() / 4),
            WireType::Fixed64 => target.reserve(content.len() / 8),
            _ => {}
        }
        let mut unknown = self.unknown;
        let mut rest = content;
        while !rest.is_empty() {
            let mut value = C::Value::default();
            let size = C::merge(&mut value, self.number, rest, self.options)?;
            if C::is_known(&value) {
                target.push(value);
            } else if let Some(fields) = unknown.as_deref_mut() {
                let (raw, _) = wire::decode_varint(rest)?;
                fields.push(UnknownField {
                    number: self.number,
                    data: UnknownFieldData::Varint(raw),
                });
            }
            rest = &rest[size..];
        }
        Ok(consumed)
    }

    /// An entry of a map.
    pub fn map<K: Decode<'a>, V: Decode<'a>>(
        self,
        target: &mut impl MapTarget<K::Value, V::Value>,
    ) -> Merged {
        if self.wire_type != WireType::LengthDelimited {
            return self.unknown();
        }
        let (entry, consumed) = wire::decode_length_delimited(self.buf)?;
        let options = self.options.nested()?;
        let (mut key, mut value) = (K::Value::default(), V::Value::default());
        let mut pos = 0;
        while pos < entry.len() {
            let (tag, tag_size) = wire::decode_tag(&entry[pos..])?;
            pos += tag_size;
            let buf = &entry[pos..];
            pos += match tag.field_number {
                1 if tag.wire_type == K::WIRE_TYPE => K::merge(&mut key, 1, buf, &options)?,
                2 if tag.wire_type == V::WIRE_TYPE => V::merge(&mut value, 2, buf, &options)?,
                number => wire::skip_field(buf, number, tag.wire_type, options.recursion_limit)?,
            };
        }
        if !V::is_known(&value) {
            return self.unknown();
        }
        target.insert_entry(key, value);
        Ok(consumed)
    }
}

/// Where the entries of a map go.
pub trait MapTarget<K, V> {
    fn insert_entry(&mut self, key: K, value: V);
}

impl<K: Ord, V> MapTarget<K, V> for BTreeMap<K, V> {
    fn insert_entry(&mut self, key: K, value: V) {
        self.insert(key, value);
    }
}

/// Maps of views keep all entries.
impl<K, V> MapTarget<K, V> for Vec<(K, V)> {
    fn insert_entry(&mut self, key: K, value: V) {
        self.push((key, value));
    }
}

// Sizes, with tags.

pub fn implicit_size<C: Implicit>(number: u32, value: &C::Value) -> usize {
    if C::is_default(value) {
        return 0;
    }
    value_size::<C>(number, value)
}

pub fn value_size<C: Codec>(number: u32, value: &C::Value) -> usize {
    wire::tag_len(number) + C::size(number, value)
}

/// Size of all values: those of an `Option`, a repeated field or a map.
pub fn values_size<'v, C: Codec>(
    number: u32,
    values: impl IntoIterator<Item = &'v C::Value>,
) -> usize
where
    C::Value: 'v,
{
    let sizes = values.into_iter().map(|v| value_size::<C>(number, v));
    sizes.sum()
}

fn packed_content_size<C: Codec>(number: u32, values: &[C::Value]) -> usize {
    match C::WIRE_TYPE {
        WireType::Fixed32 => values.len() * 4,
        WireType::Fixed64 => values.len() * 8,
        _ => values.iter().map(|value| C::size(number, value)).sum(),
    }
}

pub fn packed_size<C: Codec>(number: u32, values: &[C::Value]) -> usize {
    if values.is_empty() {
        return 0;
    }
    let content = packed_content_size::<C>(number, values);
    wire::tag_len(number) + wire::varint_len(content as u64) + content
}

/// Tags of the key and value of a map entry take one byte each.
const ENTRY_TAGS_SIZE: usize = 2;

pub fn map_size<K: Codec, V: Codec>(number: u32, map: &BTreeMap<K::Value, V::Value>) -> usize {
    let entries = map.iter().map(|(key, value)| {
        let entry = ENTRY_TAGS_SIZE + K::size(1, key) + V::size(2, value);
        wire::tag_len(number) + wire::varint_len(entry as u64) + entry
    });
    entries.sum()
}

// Output, with tags. The sizes must have been computed before.

pub fn write_implicit<C: Implicit>(number: u32, value: &C::Value, buf: &mut Vec<u8>) {
    if !C::is_default(value) {
        write_value::<C>(number, value, buf);
    }
}

pub fn write_value<C: Codec>(number: u32, value: &C::Value, buf: &mut Vec<u8>) {
    wire::encode_tag(number, C::WIRE_TYPE, buf);
    C::write(number, value, buf);
}

pub fn write_values<'v, C: Codec>(
    number: u32,
    values: impl IntoIterator<Item = &'v C::Value>,
    buf: &mut Vec<u8>,
) where
    C::Value: 'v,
{
    for value in values {
        write_value::<C>(number, value, buf);
    }
}

pub fn write_packed<C: Codec>(number: u32, values: &[C::Value], buf: &mut Vec<u8>) {
    if values.is_empty() {
        return;
    }
    wire::encode_tag(number, WireType::LengthDelimited, buf);
    wire::encode_varint(packed_content_size::<C>(number, values) as u64, buf);
    for value in values {
        C::write(number, value, buf);
    }
}

pub fn write_map<K: Codec, V: Codec>(
    number: u32,
    map: &BTreeMap<K::Value, V::Value>,
    buf: &mut Vec<u8>,
) {
    for (key, value) in map {
        let entry = ENTRY_TAGS_SIZE + K::size(1, key) + V::cached_size(2, value);
        wire::encode_tag(number, WireType::LengthDelimited, buf);
        wire::encode_varint(entry as u64, buf);
        write_value::<K>(1, key, buf);
        write_value::<V>(2, value, buf);
    }
}
