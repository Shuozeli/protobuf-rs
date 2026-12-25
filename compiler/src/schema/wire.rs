//! Minimal protobuf wire codec used by the descriptor types.
//!
//! The descriptor messages have to round-trip byte for byte, including fields
//! this crate has no type for (custom options), so every message keeps an
//! [`UnknownFieldSet`] next to its typed fields.

/// Nesting limit when decoding, the same as the official parsers use.
const MAX_DEPTH: usize = 100;

/// The bytes are not a valid protobuf message.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct DecodeError;

impl std::fmt::Display for DecodeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "malformed protobuf message")
    }
}

impl std::error::Error for DecodeError {}

/// Value of a field as it appears on the wire.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum UnknownValue {
    Varint(u64),
    Fixed64(u64),
    LengthDelimited(Vec<u8>),
    Group(UnknownFieldSet),
    Fixed32(u32),
}

/// One field number with its wire value.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UnknownField {
    pub number: u32,
    pub value: UnknownValue,
}

/// Fields kept in wire form, in the order they were added.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct UnknownFieldSet {
    pub fields: Vec<UnknownField>,
}

impl UnknownFieldSet {
    pub fn is_empty(&self) -> bool {
        self.fields.is_empty()
    }

    pub fn push(&mut self, number: u32, value: UnknownValue) {
        self.fields.push(UnknownField { number, value });
    }

    pub fn encode(&self, out: &mut Vec<u8>) {
        for field in &self.fields {
            encode_value(field.number, &field.value, out);
        }
    }

    pub fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.encode(&mut out);
        out
    }

    pub fn from_bytes(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut reader = Reader::new(bytes);
        let mut set = Self::default();
        while let Some(field) = reader.next_field()? {
            set.fields.push(field);
        }
        Ok(set)
    }
}

pub fn encode_varint(mut value: u64, out: &mut Vec<u8>) {
    while value >= 0x80 {
        out.push((value as u8 & 0x7f) | 0x80);
        value >>= 7;
    }
    out.push(value as u8);
}

pub fn encode_tag(number: u32, wire_type: u32, out: &mut Vec<u8>) {
    encode_varint(u64::from(number) << 3 | u64::from(wire_type), out);
}

pub fn encode_length_delimited(number: u32, bytes: &[u8], out: &mut Vec<u8>) {
    encode_tag(number, 2, out);
    encode_varint(bytes.len() as u64, out);
    out.extend_from_slice(bytes);
}

fn encode_value(number: u32, value: &UnknownValue, out: &mut Vec<u8>) {
    match value {
        UnknownValue::Varint(v) => {
            encode_tag(number, 0, out);
            encode_varint(*v, out);
        }
        UnknownValue::Fixed64(v) => {
            encode_tag(number, 1, out);
            out.extend_from_slice(&v.to_le_bytes());
        }
        UnknownValue::LengthDelimited(bytes) => encode_length_delimited(number, bytes, out),
        UnknownValue::Group(fields) => {
            encode_tag(number, 3, out);
            fields.encode(out);
            encode_tag(number, 4, out);
        }
        UnknownValue::Fixed32(v) => {
            encode_tag(number, 5, out);
            out.extend_from_slice(&v.to_le_bytes());
        }
    }
}

/// Reads wire fields from a byte slice.
pub struct Reader<'a> {
    bytes: &'a [u8],
    pos: usize,
    depth: usize,
}

impl<'a> Reader<'a> {
    pub fn new(bytes: &'a [u8]) -> Self {
        Self {
            bytes,
            pos: 0,
            depth: 0,
        }
    }

    pub fn is_at_end(&self) -> bool {
        self.pos == self.bytes.len()
    }

    pub fn varint(&mut self) -> Result<u64, DecodeError> {
        let mut value = 0u64;
        for shift in (0..70).step_by(7) {
            let byte = *self.bytes.get(self.pos).ok_or(DecodeError)?;
            self.pos += 1;
            if shift < 64 {
                value |= u64::from(byte & 0x7f) << shift;
            }
            if byte & 0x80 == 0 {
                return Ok(value);
            }
        }
        Err(DecodeError)
    }

    fn take(&mut self, len: usize) -> Result<&'a [u8], DecodeError> {
        let end = self.pos.checked_add(len).ok_or(DecodeError)?;
        let slice = self.bytes.get(self.pos..end).ok_or(DecodeError)?;
        self.pos = end;
        Ok(slice)
    }

    pub fn fixed32(&mut self) -> Result<u32, DecodeError> {
        let bytes: [u8; 4] = self.take(4)?.try_into().map_err(|_| DecodeError)?;
        Ok(u32::from_le_bytes(bytes))
    }

    pub fn fixed64(&mut self) -> Result<u64, DecodeError> {
        let bytes: [u8; 8] = self.take(8)?.try_into().map_err(|_| DecodeError)?;
        Ok(u64::from_le_bytes(bytes))
    }

    /// Next field, or `None` at the end of the message. An end-group tag
    /// without its start is an error.
    pub fn next_field(&mut self) -> Result<Option<UnknownField>, DecodeError> {
        if self.is_at_end() {
            return Ok(None);
        }
        let (number, wire_type) = self.tag()?;
        if wire_type == 4 {
            return Err(DecodeError);
        }
        let value = self.value(number, wire_type)?;
        Ok(Some(UnknownField { number, value }))
    }

    fn tag(&mut self) -> Result<(u32, u32), DecodeError> {
        let tag = u32::try_from(self.varint()?).map_err(|_| DecodeError)?;
        if tag >> 3 == 0 {
            return Err(DecodeError);
        }
        Ok((tag >> 3, tag & 7))
    }

    fn value(&mut self, number: u32, wire_type: u32) -> Result<UnknownValue, DecodeError> {
        match wire_type {
            0 => Ok(UnknownValue::Varint(self.varint()?)),
            1 => Ok(UnknownValue::Fixed64(self.fixed64()?)),
            2 => {
                let len = usize::try_from(self.varint()?).map_err(|_| DecodeError)?;
                Ok(UnknownValue::LengthDelimited(self.take(len)?.to_vec()))
            }
            3 => self.group(number),
            5 => Ok(UnknownValue::Fixed32(self.fixed32()?)),
            _ => Err(DecodeError),
        }
    }

    fn group(&mut self, number: u32) -> Result<UnknownValue, DecodeError> {
        self.depth += 1;
        if self.depth > MAX_DEPTH {
            return Err(DecodeError);
        }
        let mut fields = UnknownFieldSet::default();
        loop {
            let (inner, wire_type) = self.tag()?;
            if wire_type == 4 {
                if inner != number {
                    return Err(DecodeError);
                }
                self.depth -= 1;
                return Ok(UnknownValue::Group(fields));
            }
            let value = self.value(inner, wire_type)?;
            fields.push(inner, value);
        }
    }
}

/// A Rust type that is the value of one descriptor field.
pub trait FieldValue: Sized {
    fn encode_field(&self, number: u32, out: &mut Vec<u8>);

    /// `None` when the wire type or enum value does not fit; the field is then
    /// kept as an unknown field, as proto2 requires.
    fn decode_value(value: &UnknownValue) -> Option<Self>;

    /// Like [`Self::decode_value`], with an error for broken messages.
    fn try_decode_value(value: &UnknownValue) -> Result<Option<Self>, DecodeError> {
        Ok(Self::decode_value(value))
    }

    /// Combines a repeated occurrence of a singular field with the first one.
    /// The result is false when the value does not fit.
    fn merge_value(&mut self, value: &UnknownValue) -> Result<bool, DecodeError> {
        let decoded = Self::decode_value(value);
        let fits = decoded.is_some();
        if let Some(decoded) = decoded {
            *self = decoded;
        }
        Ok(fits)
    }
}

macro_rules! varint_field_value {
    ($ty:ty, $value:ident => $to:expr, $from:expr) => {
        impl FieldValue for $ty {
            fn encode_field(&self, number: u32, out: &mut Vec<u8>) {
                encode_tag(number, 0, out);
                let $value = *self;
                encode_varint($to, out);
            }

            fn decode_value(value: &UnknownValue) -> Option<Self> {
                match value {
                    UnknownValue::Varint($value) => {
                        let $value = *$value;
                        Some($from)
                    }
                    _ => None,
                }
            }
        }
    };
}

varint_field_value!(bool, v => u64::from(v), v != 0);
varint_field_value!(i32, v => i64::from(v) as u64, v as i32);
varint_field_value!(i64, v => v as u64, v as i64);
varint_field_value!(u64, v => v, v);

impl FieldValue for f64 {
    fn encode_field(&self, number: u32, out: &mut Vec<u8>) {
        encode_tag(number, 1, out);
        out.extend_from_slice(&self.to_bits().to_le_bytes());
    }

    fn decode_value(value: &UnknownValue) -> Option<Self> {
        match value {
            UnknownValue::Fixed64(bits) => Some(f64::from_bits(*bits)),
            _ => None,
        }
    }
}

impl FieldValue for String {
    fn encode_field(&self, number: u32, out: &mut Vec<u8>) {
        encode_length_delimited(number, self.as_bytes(), out);
    }

    fn decode_value(value: &UnknownValue) -> Option<Self> {
        match value {
            UnknownValue::LengthDelimited(bytes) => {
                Some(String::from_utf8_lossy(bytes).into_owned())
            }
            _ => None,
        }
    }
}

impl FieldValue for Vec<u8> {
    fn encode_field(&self, number: u32, out: &mut Vec<u8>) {
        encode_length_delimited(number, self, out);
    }

    fn decode_value(value: &UnknownValue) -> Option<Self> {
        match value {
            UnknownValue::LengthDelimited(bytes) => Some(bytes.clone()),
            _ => None,
        }
    }
}

/// A message of `descriptor.proto`.
pub trait DescriptorMessage: Default {
    /// Fully-qualified protobuf name, without a leading dot.
    const FULL_NAME: &'static str;

    /// Stores one wire field. Returns false when the message has no typed
    /// field for it.
    fn merge_field(&mut self, number: u32, value: &UnknownValue) -> Result<bool, DecodeError>;

    fn unknown_fields_mut(&mut self) -> &mut UnknownFieldSet;

    fn encode(&self, out: &mut Vec<u8>);

    fn to_bytes(&self) -> Vec<u8> {
        let mut out = Vec::new();
        self.encode(&mut out);
        out
    }

    fn merge_bytes(&mut self, bytes: &[u8]) -> Result<(), DecodeError> {
        let mut reader = Reader::new(bytes);
        while let Some(field) = reader.next_field()? {
            if !self.merge_field(field.number, &field.value)? {
                self.unknown_fields_mut().fields.push(field);
            }
        }
        Ok(())
    }

    fn from_bytes(bytes: &[u8]) -> Result<Self, DecodeError> {
        let mut message = Self::default();
        message.merge_bytes(bytes)?;
        Ok(message)
    }

    /// True when the message would serialize to nothing.
    fn is_empty(&self) -> bool {
        self.to_bytes().is_empty()
    }
}

/// Defines a message struct with its codec. Fields are listed in field-number
/// order, which is the order they are written in.
macro_rules! descriptor_message {
    (
        $(#[$meta:meta])*
        $full_name:literal => pub struct $name:ident {
            $( $(#[$field_meta:meta])* $field:ident : $rule:ident $ty:ty = $number:literal, )*
        }
    ) => {
        $(#[$meta])*
        #[derive(Debug, Clone, Default, PartialEq)]
        pub struct $name {
            $( $(#[$field_meta])* pub $field: descriptor_message!(@type $rule $ty), )*
            /// Fields without a typed member, such as custom options.
            pub unknown_fields: $crate::schema::wire::UnknownFieldSet,
        }

        impl $crate::schema::wire::DescriptorMessage for $name {
            const FULL_NAME: &'static str = $full_name;

            fn merge_field(
                &mut self,
                number: u32,
                value: &$crate::schema::wire::UnknownValue,
            ) -> Result<bool, $crate::schema::wire::DecodeError> {
                match number {
                    $( $number => descriptor_message!(@merge $rule self.$field, value), )*
                    _ => Ok(false),
                }
            }

            fn unknown_fields_mut(&mut self) -> &mut $crate::schema::wire::UnknownFieldSet {
                &mut self.unknown_fields
            }

            fn encode(&self, out: &mut Vec<u8>) {
                $( descriptor_message!(@encode $rule self.$field, $number, out); )*
                self.unknown_fields.encode(out);
            }
        }

        impl $crate::schema::wire::FieldValue for $name {
            fn encode_field(&self, number: u32, out: &mut Vec<u8>) {
                let bytes = $crate::schema::wire::DescriptorMessage::to_bytes(self);
                $crate::schema::wire::encode_length_delimited(number, &bytes, out);
            }

            fn decode_value(value: &$crate::schema::wire::UnknownValue) -> Option<Self> {
                <Self as $crate::schema::wire::FieldValue>::try_decode_value(value).ok().flatten()
            }

            fn try_decode_value(
                value: &$crate::schema::wire::UnknownValue,
            ) -> Result<Option<Self>, $crate::schema::wire::DecodeError> {
                let mut message = Self::default();
                let fits = $crate::schema::wire::FieldValue::merge_value(&mut message, value)?;
                Ok(fits.then_some(message))
            }

            fn merge_value(
                &mut self,
                value: &$crate::schema::wire::UnknownValue,
            ) -> Result<bool, $crate::schema::wire::DecodeError> {
                let $crate::schema::wire::UnknownValue::LengthDelimited(bytes) = value else {
                    return Ok(false);
                };
                $crate::schema::wire::DescriptorMessage::merge_bytes(self, bytes)?;
                Ok(true)
            }
        }
    };

    (@type optional $ty:ty) => { Option<$ty> };
    (@type required $ty:ty) => { $ty };
    (@type repeated $ty:ty) => { Vec<$ty> };
    (@type packed $ty:ty) => { Vec<$ty> };

    (@merge optional $slot:expr, $value:expr) => {
        $crate::schema::wire::merge_optional(&mut $slot, $value)
    };
    (@merge required $slot:expr, $value:expr) => {
        $crate::schema::wire::FieldValue::merge_value(&mut $slot, $value)
    };
    (@merge repeated $slot:expr, $value:expr) => {
        $crate::schema::wire::merge_repeated(&mut $slot, $value)
    };
    (@merge packed $slot:expr, $value:expr) => {
        $crate::schema::wire::merge_int32_list(&mut $slot, $value)
    };

    (@encode optional $slot:expr, $number:literal, $out:expr) => {
        if let Some(value) = &$slot {
            $crate::schema::wire::FieldValue::encode_field(value, $number, $out);
        }
    };
    (@encode required $slot:expr, $number:literal, $out:expr) => {
        $crate::schema::wire::FieldValue::encode_field(&$slot, $number, $out);
    };
    (@encode repeated $slot:expr, $number:literal, $out:expr) => {
        for value in &$slot {
            $crate::schema::wire::FieldValue::encode_field(value, $number, $out);
        }
    };
    (@encode packed $slot:expr, $number:literal, $out:expr) => {
        $crate::schema::wire::encode_packed_int32(&$slot, $number, $out);
    };
}
pub(crate) use descriptor_message;

pub fn merge_optional<T: FieldValue>(
    slot: &mut Option<T>,
    value: &UnknownValue,
) -> Result<bool, DecodeError> {
    if let Some(existing) = slot {
        return existing.merge_value(value);
    }
    *slot = T::try_decode_value(value)?;
    Ok(slot.is_some())
}

pub fn merge_repeated<T: FieldValue>(
    slot: &mut Vec<T>,
    value: &UnknownValue,
) -> Result<bool, DecodeError> {
    let decoded = T::try_decode_value(value)?;
    let fits = decoded.is_some();
    slot.extend(decoded);
    Ok(fits)
}

/// Accepts both the packed and the one-tag-per-element encoding.
pub fn merge_int32_list(slot: &mut Vec<i32>, value: &UnknownValue) -> Result<bool, DecodeError> {
    match value {
        UnknownValue::Varint(v) => slot.push(*v as i32),
        UnknownValue::LengthDelimited(bytes) => {
            let mut reader = Reader::new(bytes);
            while !reader.is_at_end() {
                slot.push(reader.varint()? as i32);
            }
        }
        _ => return Ok(false),
    }
    Ok(true)
}

pub fn encode_packed_int32(values: &[i32], number: u32, out: &mut Vec<u8>) {
    if values.is_empty() {
        return;
    }
    let mut packed = Vec::new();
    for value in values {
        encode_varint(i64::from(*value) as u64, &mut packed);
    }
    encode_length_delimited(number, &packed, out);
}
