//! Typed access to extensions.
//!
//! Messages keep the fields of `extend` blocks in their unknown fields.
//! Generated code has a constant for each extension that finds and decodes
//! them.

use core::marker::PhantomData;

#[cfg(not(feature = "std"))]
use alloc::vec::Vec;

use crate::codec::Codec;
use crate::error::DecodeError;
use crate::field::{self, Field};
use crate::message::DecodeOptions;
use crate::unknown_fields::{self, UnknownFields};
use crate::wire;

/// Calls a function for all fields with a number.
fn read_fields(
    fields: &UnknownFields,
    number: u32,
    mut read: impl FnMut(Field) -> Result<usize, DecodeError>,
) -> Result<(), DecodeError> {
    let options = DecodeOptions::default();
    for field in fields.iter().filter(|field| field.number == number) {
        let mut buf = Vec::with_capacity(field.encoded_len());
        field.write_to(&mut buf);
        let (tag, consumed) = wire::decode_tag(&buf)?;
        read(Field {
            number,
            wire_type: tag.wire_type,
            buf: &buf[consumed..],
            options: &options,
            unknown: None,
        })?;
    }
    Ok(())
}

/// Replaces all fields with a number by encoded ones.
fn replace_fields(fields: &mut UnknownFields, number: u32, encoded: &[u8]) {
    fields.retain(|field| field.number != number);
    let limit = DecodeOptions::default().recursion_limit;
    let mut pos = 0;
    while pos < encoded.len() {
        let field = wire::decode_tag(&encoded[pos..]).and_then(|(tag, consumed)| {
            let buf = &encoded[pos + consumed..];
            let (field, size) =
                unknown_fields::decode_unknown_field(buf, number, tag.wire_type, limit)?;
            Ok((field, consumed + size))
        });
        let (field, consumed) = field.expect("fields written by a codec can be read");
        fields.push(field);
        pos += consumed;
    }
}

/// An extension with one value.
pub struct Extension<C: Codec> {
    pub number: u32,
    /// Full name of the extension.
    pub name: &'static str,
    /// The value if it is not set.
    default_value: fn() -> C::Value,
}

impl<C: Codec> Extension<C> {
    pub const fn new(number: u32, name: &'static str, default_value: fn() -> C::Value) -> Self {
        Self {
            number,
            name,
            default_value,
        }
    }

    /// The value, if it is set.
    pub fn get(&self, fields: &UnknownFields) -> Result<Option<C::Value>, DecodeError> {
        let mut value = None;
        read_fields(fields, self.number, |field| field.optional::<C>(&mut value))?;
        Ok(value)
    }

    /// The value, or the default if it is not set.
    pub fn get_or_default(&self, fields: &UnknownFields) -> Result<C::Value, DecodeError> {
        let value = self.get(fields)?;
        Ok(value.unwrap_or_else(self.default_value))
    }

    /// Whether the message has a field with this number.
    pub fn is_set(&self, fields: &UnknownFields) -> bool {
        fields.iter().any(|field| field.number == self.number)
    }

    /// Sets the value.
    pub fn set(&self, fields: &mut UnknownFields, value: &C::Value) {
        let mut buf = Vec::with_capacity(field::value_size::<C>(self.number, value));
        field::write_value::<C>(self.number, value, &mut buf);
        replace_fields(fields, self.number, &buf);
    }

    /// Removes the value.
    pub fn clear(&self, fields: &mut UnknownFields) {
        replace_fields(fields, self.number, &[]);
    }
}

/// A repeated extension.
pub struct RepeatedExtension<C: Codec> {
    pub number: u32,
    /// Full name of the extension.
    pub name: &'static str,
    is_packed: bool,
    codec: PhantomData<fn() -> C>,
}

impl<C: Codec> RepeatedExtension<C> {
    pub const fn new(number: u32, name: &'static str, is_packed: bool) -> Self {
        Self {
            number,
            name,
            is_packed,
            codec: PhantomData,
        }
    }

    /// All values.
    pub fn get(&self, fields: &UnknownFields) -> Result<Vec<C::Value>, DecodeError> {
        let mut values = Vec::new();
        read_fields(fields, self.number, |field| {
            field.repeated::<C>(&mut values)
        })?;
        Ok(values)
    }

    /// Replaces the values.
    pub fn set(&self, fields: &mut UnknownFields, values: &[C::Value]) {
        let mut buf = Vec::new();
        if self.is_packed {
            buf.reserve(field::packed_size::<C>(self.number, values));
            field::write_packed::<C>(self.number, values, &mut buf);
        } else {
            buf.reserve(field::values_size::<C>(self.number, values));
            field::write_values::<C>(self.number, values, &mut buf);
        }
        replace_fields(fields, self.number, &buf);
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::codec::{Sint32, Str};
    use crate::unknown_fields::{UnknownField, UnknownFieldData};

    const COUNT: Extension<Sint32> = Extension::new(100, "test.count", || 7);
    const NAMES: RepeatedExtension<Str> = RepeatedExtension::new(101, "test.names", false);
    const COUNTS: RepeatedExtension<Sint32> = RepeatedExtension::new(102, "test.counts", true);

    #[test]
    fn unset_extension_has_its_default() {
        // Arrange
        let fields = UnknownFields::default();

        // Act
        let value = COUNT.get_or_default(&fields).unwrap();

        // Assert
        assert_eq!(value, 7);
        assert!(!COUNT.is_set(&fields));
    }

    #[test]
    fn last_value_wins() {
        // Arrange
        let mut fields = UnknownFields::default();
        for raw in [2, 3] {
            fields.push(UnknownField {
                number: 100,
                data: UnknownFieldData::Varint(raw),
            });
        }

        // Act
        let value = COUNT.get(&fields).unwrap();

        // Assert
        assert_eq!(value, Some(-2));
    }

    #[test]
    fn set_replaces_the_value() {
        // Arrange
        let mut fields = UnknownFields::default();
        COUNT.set(&mut fields, &1);

        // Act
        COUNT.set(&mut fields, &-5);

        // Assert
        assert_eq!(COUNT.get(&fields).unwrap(), Some(-5));
        assert_eq!(fields.len(), 1);
    }

    #[test]
    fn repeated_values_round_trip() {
        // Arrange
        let mut fields = UnknownFields::default();

        // Act
        NAMES.set(&mut fields, &["a".into(), "b".into()]);
        COUNTS.set(&mut fields, &[1, -1]);

        // Assert
        assert_eq!(NAMES.get(&fields).unwrap(), ["a", "b"]);
        assert_eq!(COUNTS.get(&fields).unwrap(), [1, -1]);
        assert_eq!(fields.len(), 3);
    }
}
