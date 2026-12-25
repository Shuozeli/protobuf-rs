//! How the values of each kind of field are encoded.
//!
//! Generated code names a codec for every field, such as [`Sint32`] or
//! `Delimited<Person>`, and leaves the rest to the functions in
//! [`field`](crate::field).

use core::marker::PhantomData;

#[cfg(not(feature = "std"))]
use alloc::{
    boxed::Box,
    string::{String, ToString},
    vec::Vec,
};

use crate::enumeration::{EnumValue, Enumeration};
use crate::error::DecodeError;
use crate::message::{self, DecodeOptions, Message};
use crate::view::{self, MessageView};
use crate::wire::{self, WireType};

/// Reads values that may borrow from the input.
pub trait Decode<'a> {
    type Value: Default;

    /// Wire type of a single value.
    const WIRE_TYPE: WireType;

    /// Whether repeated values can share one length-delimited field.
    const PACKABLE: bool;

    /// Whether another value is added to the one read before, as with messages.
    const MERGES: bool;

    /// Reads a value after its tag. Returns the number of bytes consumed.
    fn merge(
        value: &mut Self::Value,
        number: u32,
        buf: &'a [u8],
        options: &DecodeOptions,
    ) -> Result<usize, DecodeError>;

    /// False for numbers a closed enum does not have. They belong to the
    /// unknown fields.
    fn is_known(value: &Self::Value) -> bool;
}

/// Reads and writes values that own their data.
pub trait Codec {
    type Value: Default + Clone;

    const WIRE_TYPE: WireType;
    const PACKABLE: bool = false;
    const MERGES: bool = false;

    /// Size after the tag. Messages keep their size for `write`.
    fn size(number: u32, value: &Self::Value) -> usize;

    /// The size computed by the last call of `size`.
    fn cached_size(number: u32, value: &Self::Value) -> usize {
        Self::size(number, value)
    }

    /// Writes the value after its tag.
    fn write(number: u32, value: &Self::Value, buf: &mut Vec<u8>);

    /// Reads a value after its tag. Returns the number of bytes consumed.
    fn merge(
        value: &mut Self::Value,
        number: u32,
        buf: &[u8],
        options: &DecodeOptions,
    ) -> Result<usize, DecodeError>;

    /// False for numbers a closed enum does not have.
    fn is_known(_value: &Self::Value) -> bool {
        true
    }
}

impl<'a, C: Codec> Decode<'a> for C {
    type Value = C::Value;

    const WIRE_TYPE: WireType = C::WIRE_TYPE;
    const PACKABLE: bool = C::PACKABLE;
    const MERGES: bool = C::MERGES;

    fn merge(
        value: &mut C::Value,
        number: u32,
        buf: &'a [u8],
        options: &DecodeOptions,
    ) -> Result<usize, DecodeError> {
        <C as Codec>::merge(value, number, buf, options)
    }

    fn is_known(value: &C::Value) -> bool {
        <C as Codec>::is_known(value)
    }
}

/// Codecs of fields that are left out when they have the default value.
pub trait Implicit: Codec {
    fn is_default(value: &Self::Value) -> bool;
}

macro_rules! varint {
    ($($(#[$doc:meta])* $name:ident($type:ty): $encode:expr, $decode:expr;)*) => {
        $(
            $(#[$doc])*
            pub struct $name;

            impl Codec for $name {
                type Value = $type;
                const WIRE_TYPE: WireType = WireType::Varint;
                const PACKABLE: bool = true;

                fn size(_number: u32, value: &$type) -> usize {
                    let encode: fn($type) -> u64 = $encode;
                    wire::varint_len(encode(*value))
                }

                fn write(_number: u32, value: &$type, buf: &mut Vec<u8>) {
                    let encode: fn($type) -> u64 = $encode;
                    wire::encode_varint(encode(*value), buf);
                }

                fn merge(
                    value: &mut $type,
                    _number: u32,
                    buf: &[u8],
                    _options: &DecodeOptions,
                ) -> Result<usize, DecodeError> {
                    let decode: fn(u64) -> $type = $decode;
                    let (raw, consumed) = wire::decode_varint(buf)?;
                    *value = decode(raw);
                    Ok(consumed)
                }
            }

            impl Implicit for $name {
                fn is_default(value: &$type) -> bool {
                    *value == <$type>::default()
                }
            }
        )*
    };
}

varint! {
    /// `int32`
    Int32(i32): |v| v as u64, |raw| raw as i32;
    /// `int64`
    Int64(i64): |v| v as u64, |raw| raw as i64;
    /// `uint32`
    Uint32(u32): u64::from, |raw| raw as u32;
    /// `uint64`
    Uint64(u64): |v| v, |raw| raw;
    /// `sint32`
    Sint32(i32): |v| u64::from(wire::zigzag_encode_32(v)), |raw| wire::zigzag_decode_32(raw as u32);
    /// `sint64`
    Sint64(i64): wire::zigzag_encode_64, wire::zigzag_decode_64;
    /// `bool`
    Bool(bool): u64::from, |raw| raw != 0;
}

macro_rules! fixed {
    ($($(#[$doc:meta])* $name:ident($type:ty, $bits:ty): $wire_type:ident, $size:literal,
        $read:ident, $write:ident, $encode:expr, $decode:expr;)*) => {
        $(
            $(#[$doc])*
            pub struct $name;

            impl Codec for $name {
                type Value = $type;
                const WIRE_TYPE: WireType = WireType::$wire_type;
                const PACKABLE: bool = true;

                fn size(_number: u32, _value: &$type) -> usize {
                    $size
                }

                fn write(_number: u32, value: &$type, buf: &mut Vec<u8>) {
                    let encode: fn($type) -> $bits = $encode;
                    wire::$write(encode(*value), buf);
                }

                fn merge(
                    value: &mut $type,
                    _number: u32,
                    buf: &[u8],
                    _options: &DecodeOptions,
                ) -> Result<usize, DecodeError> {
                    let decode: fn($bits) -> $type = $decode;
                    let (raw, consumed) = wire::$read(buf)?;
                    *value = decode(raw);
                    Ok(consumed)
                }
            }

            impl Implicit for $name {
                /// Compares the bits: `-0.0` is not the default.
                fn is_default(value: &$type) -> bool {
                    let encode: fn($type) -> $bits = $encode;
                    encode(*value) == 0
                }
            }
        )*
    };
}

fixed! {
    /// `fixed32`
    Fixed32(u32, u32): Fixed32, 4, decode_fixed32, encode_fixed32, |v| v, |raw| raw;
    /// `sfixed32`
    Sfixed32(i32, u32): Fixed32, 4, decode_fixed32, encode_fixed32, |v| v as u32, |raw| raw as i32;
    /// `float`
    Float(f32, u32): Fixed32, 4, decode_fixed32, encode_fixed32, f32::to_bits, f32::from_bits;
    /// `fixed64`
    Fixed64(u64, u64): Fixed64, 8, decode_fixed64, encode_fixed64, |v| v, |raw| raw;
    /// `sfixed64`
    Sfixed64(i64, u64): Fixed64, 8, decode_fixed64, encode_fixed64, |v| v as u64, |raw| raw as i64;
    /// `double`
    Double(f64, u64): Fixed64, 8, decode_fixed64, encode_fixed64, f64::to_bits, f64::from_bits;
}

fn write_bytes(bytes: &[u8], buf: &mut Vec<u8>) {
    wire::encode_varint(bytes.len() as u64, buf);
    buf.extend_from_slice(bytes);
}

fn length_delimited_size(length: usize) -> usize {
    wire::varint_len(length as u64) + length
}

fn decode_str(buf: &[u8]) -> Result<(&str, usize), DecodeError> {
    let (bytes, consumed) = wire::decode_length_delimited(buf)?;
    let text = core::str::from_utf8(bytes).map_err(|_| DecodeError::InvalidUtf8)?;
    Ok((text, consumed))
}

/// `string`
pub struct Str;

impl Codec for Str {
    type Value = String;
    const WIRE_TYPE: WireType = WireType::LengthDelimited;

    fn size(_number: u32, value: &String) -> usize {
        length_delimited_size(value.len())
    }

    fn write(_number: u32, value: &String, buf: &mut Vec<u8>) {
        write_bytes(value.as_bytes(), buf);
    }

    fn merge(
        value: &mut String,
        _number: u32,
        buf: &[u8],
        _options: &DecodeOptions,
    ) -> Result<usize, DecodeError> {
        let (text, consumed) = decode_str(buf)?;
        *value = text.to_string();
        Ok(consumed)
    }
}

impl Implicit for Str {
    fn is_default(value: &String) -> bool {
        value.is_empty()
    }
}

/// `bytes`
pub struct Bytes;

impl Codec for Bytes {
    type Value = Vec<u8>;
    const WIRE_TYPE: WireType = WireType::LengthDelimited;

    fn size(_number: u32, value: &Vec<u8>) -> usize {
        length_delimited_size(value.len())
    }

    fn write(_number: u32, value: &Vec<u8>, buf: &mut Vec<u8>) {
        write_bytes(value, buf);
    }

    fn merge(
        value: &mut Vec<u8>,
        _number: u32,
        buf: &[u8],
        _options: &DecodeOptions,
    ) -> Result<usize, DecodeError> {
        let (bytes, consumed) = wire::decode_length_delimited(buf)?;
        *value = bytes.to_vec();
        Ok(consumed)
    }
}

impl Implicit for Bytes {
    fn is_default(value: &Vec<u8>) -> bool {
        value.is_empty()
    }
}

/// An enum that keeps numbers it does not know.
pub struct OpenEnum<E>(PhantomData<E>);

/// An enum whose unknown numbers belong to the unknown fields.
pub struct ClosedEnum<E>(PhantomData<E>);

macro_rules! enumeration {
    ($($name:ident { $($is_known:tt)* })*) => {
        $(
            impl<E: Enumeration> Codec for $name<E> {
                type Value = EnumValue<E>;
                const WIRE_TYPE: WireType = WireType::Varint;
                const PACKABLE: bool = true;

                fn size(number: u32, value: &EnumValue<E>) -> usize {
                    Int32::size(number, &value.to_i32())
                }

                fn write(number: u32, value: &EnumValue<E>, buf: &mut Vec<u8>) {
                    Int32::write(number, &value.to_i32(), buf);
                }

                fn merge(
                    value: &mut EnumValue<E>,
                    _number: u32,
                    buf: &[u8],
                    _options: &DecodeOptions,
                ) -> Result<usize, DecodeError> {
                    let (raw, consumed) = wire::decode_varint(buf)?;
                    *value = EnumValue::from(raw as i32);
                    Ok(consumed)
                }

                $($is_known)*
            }

            impl<E: Enumeration> Implicit for $name<E> {
                fn is_default(value: &EnumValue<E>) -> bool {
                    value.to_i32() == 0
                }
            }
        )*
    };
}

enumeration! {
    OpenEnum {}
    ClosedEnum {
        fn is_known(value: &EnumValue<E>) -> bool {
            value.is_known()
        }
    }
}

/// A message with a length before it.
pub struct Delimited<M>(PhantomData<M>);

impl<M: Message> Codec for Delimited<M> {
    type Value = M;
    const WIRE_TYPE: WireType = WireType::LengthDelimited;
    const MERGES: bool = true;

    fn size(_number: u32, value: &M) -> usize {
        length_delimited_size(value.compute_size() as usize)
    }

    fn cached_size(_number: u32, value: &M) -> usize {
        length_delimited_size(value.cached_size().get() as usize)
    }

    fn write(_number: u32, value: &M, buf: &mut Vec<u8>) {
        wire::encode_varint(u64::from(value.cached_size().get()), buf);
        value.write_to(buf);
    }

    fn merge(
        value: &mut M,
        _number: u32,
        buf: &[u8],
        options: &DecodeOptions,
    ) -> Result<usize, DecodeError> {
        let (body, consumed) = wire::decode_length_delimited(buf)?;
        message::merge_fields(value, body, &options.nested()?)?;
        Ok(consumed)
    }
}

/// A message between two tags: a proto2 `group`, or a field with the feature
/// `message_encoding = DELIMITED`.
pub struct Group<M>(PhantomData<M>);

impl<M: Message> Codec for Group<M> {
    type Value = M;
    const WIRE_TYPE: WireType = WireType::StartGroup;
    const MERGES: bool = true;

    fn size(number: u32, value: &M) -> usize {
        value.compute_size() as usize + wire::tag_len(number)
    }

    fn cached_size(number: u32, value: &M) -> usize {
        value.cached_size().get() as usize + wire::tag_len(number)
    }

    fn write(number: u32, value: &M, buf: &mut Vec<u8>) {
        value.write_to(buf);
        wire::encode_tag(number, WireType::EndGroup, buf);
    }

    fn merge(
        value: &mut M,
        number: u32,
        buf: &[u8],
        options: &DecodeOptions,
    ) -> Result<usize, DecodeError> {
        message::merge_group(value, number, buf, &options.nested()?)
    }
}

/// Values on the heap, for messages in a oneof.
pub struct Boxed<C>(PhantomData<C>);

impl<C: Codec> Codec for Boxed<C> {
    type Value = Box<C::Value>;
    const WIRE_TYPE: WireType = C::WIRE_TYPE;
    const PACKABLE: bool = C::PACKABLE;
    const MERGES: bool = C::MERGES;

    fn size(number: u32, value: &Box<C::Value>) -> usize {
        C::size(number, value)
    }

    fn cached_size(number: u32, value: &Box<C::Value>) -> usize {
        C::cached_size(number, value)
    }

    fn write(number: u32, value: &Box<C::Value>, buf: &mut Vec<u8>) {
        C::write(number, value, buf);
    }

    fn merge(
        value: &mut Box<C::Value>,
        number: u32,
        buf: &[u8],
        options: &DecodeOptions,
    ) -> Result<usize, DecodeError> {
        <C as Codec>::merge(value, number, buf, options)
    }

    fn is_known(value: &Box<C::Value>) -> bool {
        <C as Codec>::is_known(value)
    }
}

// Codecs of views.

macro_rules! borrowed {
    ($($(#[$doc:meta])* $name:ident($type:ty): $decode:path;)*) => {
        $(
            $(#[$doc])*
            pub struct $name;

            impl<'a> Decode<'a> for $name {
                type Value = $type;
                const WIRE_TYPE: WireType = WireType::LengthDelimited;
                const PACKABLE: bool = false;
                const MERGES: bool = false;

                fn merge(
                    value: &mut $type,
                    _number: u32,
                    buf: &'a [u8],
                    _options: &DecodeOptions,
                ) -> Result<usize, DecodeError> {
                    let (borrowed, consumed) = $decode(buf)?;
                    *value = borrowed;
                    Ok(consumed)
                }

                fn is_known(_value: &$type) -> bool {
                    true
                }
            }
        )*
    };
}

borrowed! {
    /// `string`, borrowed from the input
    StrRef(&'a str): decode_str;
    /// `bytes`, borrowed from the input
    BytesRef(&'a [u8]): wire::decode_length_delimited;
}

/// The view of a message with a length before it.
pub struct DelimitedView<V>(PhantomData<V>);

/// The view of a message between two tags.
pub struct GroupView<V>(PhantomData<V>);

impl<'a, V: MessageView<'a>> Decode<'a> for DelimitedView<V> {
    type Value = V;
    const WIRE_TYPE: WireType = WireType::LengthDelimited;
    const PACKABLE: bool = false;
    const MERGES: bool = true;

    fn merge(
        value: &mut V,
        _number: u32,
        buf: &'a [u8],
        options: &DecodeOptions,
    ) -> Result<usize, DecodeError> {
        let (body, consumed) = wire::decode_length_delimited(buf)?;
        view::merge_fields(value, body, options.nested()?.recursion_limit)?;
        Ok(consumed)
    }

    fn is_known(_value: &V) -> bool {
        true
    }
}

impl<'a, V: MessageView<'a>> Decode<'a> for GroupView<V> {
    type Value = V;
    const WIRE_TYPE: WireType = WireType::StartGroup;
    const PACKABLE: bool = false;
    const MERGES: bool = true;

    fn merge(
        value: &mut V,
        number: u32,
        buf: &'a [u8],
        options: &DecodeOptions,
    ) -> Result<usize, DecodeError> {
        view::merge_group(value, number, buf, options.nested()?.recursion_limit)
    }

    fn is_known(_value: &V) -> bool {
        true
    }
}

/// Views on the heap, for messages that may contain themselves.
pub struct BoxedView<C>(PhantomData<C>);

impl<'a, C: Decode<'a>> Decode<'a> for BoxedView<C> {
    type Value = Box<C::Value>;
    const WIRE_TYPE: WireType = C::WIRE_TYPE;
    const PACKABLE: bool = C::PACKABLE;
    const MERGES: bool = C::MERGES;

    fn merge(
        value: &mut Box<C::Value>,
        number: u32,
        buf: &'a [u8],
        options: &DecodeOptions,
    ) -> Result<usize, DecodeError> {
        C::merge(value, number, buf, options)
    }

    fn is_known(value: &Box<C::Value>) -> bool {
        C::is_known(value)
    }
}
