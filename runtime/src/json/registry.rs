//! Types that are only known by name in JSON.

use std::collections::BTreeMap;
use std::fmt;

use super::input::repeated_from_json;
use super::output::repeated_to_json;
use super::{Json, JsonCodec, JsonError, JsonMessage, ParseOptions, PrintOptions};
use crate::error::DecodeError;
use crate::extension::{Extension, RepeatedExtension};
use crate::message::{self, DecodeOptions};
use crate::unknown_fields::UnknownFields;

/// The messages that can be in a `google.protobuf.Any`, and the extensions.
///
/// Generated files have a function `register_types` that adds all of theirs.
#[derive(Debug, Default)]
pub struct TypeRegistry {
    messages: BTreeMap<&'static str, MessageType>,
    /// By the message they belong to and their number.
    extensions: BTreeMap<(&'static str, u32), &'static dyn JsonExtension>,
}

pub(super) struct MessageType {
    /// Whether the JSON is something else than an object with the fields.
    pub is_special: bool,
    /// From the binary format.
    pub to_json: fn(&[u8], &PrintOptions) -> Result<Json, JsonError>,
    /// To the binary format.
    pub from_json: fn(&Json, &ParseOptions) -> Result<Vec<u8>, JsonError>,
}

impl fmt::Debug for MessageType {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("MessageType")
            .field("is_special", &self.is_special)
            .finish_non_exhaustive()
    }
}

impl TypeRegistry {
    pub fn add_message<M: JsonMessage>(&mut self) {
        let message = MessageType {
            is_special: M::IS_SPECIAL,
            to_json: |bytes, options| {
                let decode_options = DecodeOptions {
                    allow_partial: true,
                    ..DecodeOptions::default()
                };
                let message = message::decode_with_options::<M>(bytes, &decode_options);
                message.map_err(from_decode_error)?.to_json(options)
            },
            from_json: |json, options| {
                let mut message = M::default();
                message.merge_json(json, options)?;
                Ok(message::encode(&message))
            },
        };
        self.messages.insert(M::full_name(), message);
    }

    /// Adds an extension of the message with the full name `extendee`.
    pub fn add_extension(&mut self, extendee: &'static str, extension: &'static dyn JsonExtension) {
        let key = (extendee, extension.number());
        self.extensions.insert(key, extension);
    }

    pub(super) fn message(&self, full_name: &str) -> Option<&MessageType> {
        self.messages.get(full_name)
    }

    pub(super) fn extensions_of<'r>(
        &'r self,
        extendee: &'static str,
    ) -> impl Iterator<Item = &'static dyn JsonExtension> + 'r {
        let range = self.extensions.range((extendee, 0)..=(extendee, u32::MAX));
        range.map(|(_, extension)| *extension)
    }
}

fn from_decode_error(error: DecodeError) -> JsonError {
    JsonError::new(error.to_string())
}

/// An extension of any type.
pub trait JsonExtension: Send + Sync {
    /// Full name of the extension.
    fn name(&self) -> &'static str;

    fn number(&self) -> u32;

    /// `None` if the extension is not set.
    fn to_json(
        &self,
        fields: &UnknownFields,
        options: &PrintOptions,
    ) -> Result<Option<Json>, JsonError>;

    fn merge_json(
        &self,
        fields: &mut UnknownFields,
        json: &Json,
        options: &ParseOptions,
    ) -> Result<(), JsonError>;
}

impl fmt::Debug for dyn JsonExtension {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_tuple("JsonExtension").field(&self.name()).finish()
    }
}

impl<C: JsonCodec> JsonExtension for Extension<C> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn number(&self) -> u32 {
        self.number
    }

    fn to_json(
        &self,
        fields: &UnknownFields,
        options: &PrintOptions,
    ) -> Result<Option<Json>, JsonError> {
        let value = self.get(fields).map_err(from_decode_error)?;
        value.map(|value| C::to_json(&value, options)).transpose()
    }

    fn merge_json(
        &self,
        fields: &mut UnknownFields,
        json: &Json,
        options: &ParseOptions,
    ) -> Result<(), JsonError> {
        if let Some(value) = C::from_json(json, options)? {
            self.set(fields, &value);
        }
        Ok(())
    }
}

impl<C: JsonCodec> JsonExtension for RepeatedExtension<C> {
    fn name(&self) -> &'static str {
        self.name
    }

    fn number(&self) -> u32 {
        self.number
    }

    fn to_json(
        &self,
        fields: &UnknownFields,
        options: &PrintOptions,
    ) -> Result<Option<Json>, JsonError> {
        let values = self.get(fields).map_err(from_decode_error)?;
        if values.is_empty() {
            return Ok(None);
        }
        repeated_to_json::<C>(&values, options).map(Some)
    }

    fn merge_json(
        &self,
        fields: &mut UnknownFields,
        json: &Json,
        options: &ParseOptions,
    ) -> Result<(), JsonError> {
        self.set(fields, &repeated_from_json::<C>(json, options)?);
        Ok(())
    }
}
