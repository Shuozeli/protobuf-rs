//! The JSON format of Protobuf.
//!
//! Generated messages implement [`JsonMessage`] when the compiler runs with
//! the option `json`:
//!
//! ```ignore
//! let text = json::to_string(&message)?;
//! let message: Person = json::from_str(&text)?;
//! ```
//!
//! They implement `Serialize` and `Deserialize` of `serde` too, with the same
//! format. [`TypeRegistry`] has the types of `google.protobuf.Any` and the
//! extensions.

use std::fmt;
use std::sync::Arc;

use crate::message;

mod codec;
mod input;
mod output;
mod registry;
mod scalar;
mod value;
pub mod well_known;

/// For the generated code.
pub use serde;

pub use codec::{JsonCodec, JsonKey};
pub use input::InputField;
pub use output::OutputFields;
pub use registry::{JsonExtension, TypeRegistry};
pub use value::Json;

/// Why a message could not be read or written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct JsonError {
    /// The field, such as `items[2].name`. Empty for the whole message.
    path: String,
    message: String,
}

impl JsonError {
    pub fn new(message: impl Into<String>) -> Self {
        Self {
            path: String::new(),
            message: message.into(),
        }
    }

    pub(crate) fn expected(what: &str, json: &Json) -> Self {
        Self::new(format!("expected {what}, found {}", json.kind()))
    }

    /// Adds the name of the field that has the error.
    pub(crate) fn in_field(mut self, name: &str) -> Self {
        let separator = if self.path.is_empty() || self.path.starts_with('[') {
            ""
        } else {
            "."
        };
        self.path = format!("{name}{separator}{}", self.path);
        self
    }

    /// Adds the index or key of the value that has the error.
    pub(crate) fn at(self, index: impl fmt::Display) -> Self {
        self.in_field(&format!("[{index}]"))
    }
}

impl fmt::Display for JsonError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.path.is_empty() {
            return f.write_str(&self.message);
        }
        write!(f, "{}: {}", self.path, self.message)
    }
}

impl std::error::Error for JsonError {}

/// How messages are written.
#[derive(Debug, Clone)]
pub struct PrintOptions {
    /// Use the names of the `.proto` file instead of lowerCamelCase.
    pub preserve_proto_field_names: bool,
    /// Write fields that have the default value, unless they say whether they
    /// are set.
    pub always_print_fields_without_presence: bool,
    /// Write the numbers of enums instead of the names.
    pub enums_as_ints: bool,
    pub registry: Arc<TypeRegistry>,
    /// How many `google.protobuf.Any` can be inside of each other.
    pub recursion_limit: u32,
}

impl Default for PrintOptions {
    fn default() -> Self {
        Self {
            preserve_proto_field_names: false,
            always_print_fields_without_presence: false,
            enums_as_ints: false,
            registry: Arc::default(),
            recursion_limit: 100,
        }
    }
}

/// How messages are read.
#[derive(Debug, Clone)]
pub struct ParseOptions {
    /// Skip fields and names of enum values that do not exist.
    pub ignore_unknown_fields: bool,
    /// Accept messages without all their required fields.
    pub allow_partial: bool,
    pub registry: Arc<TypeRegistry>,
    /// How many arrays and objects can be inside of each other.
    pub recursion_limit: u32,
}

impl Default for ParseOptions {
    fn default() -> Self {
        Self {
            ignore_unknown_fields: false,
            allow_partial: false,
            registry: Arc::default(),
            recursion_limit: 100,
        }
    }
}

/// Messages with a JSON format. Implemented by generated code.
pub trait JsonMessage: message::Message {
    /// Whether the JSON is something else than an object with the fields, as
    /// for `google.protobuf.Timestamp`.
    const IS_SPECIAL: bool = false;

    /// Whether `null` is a value and not an unset field.
    const NULL_IS_VALUE: bool = false;

    /// Adds the fields that are set.
    fn print_fields(&self, _out: &mut OutputFields) -> Result<(), JsonError> {
        Ok(())
    }

    /// Reads a field. Returns its JSON name, or `None` if it does not exist.
    fn merge_json_field(&mut self, _field: &InputField) -> Result<Option<&'static str>, JsonError> {
        Ok(None)
    }

    fn to_json(&self, options: &PrintOptions) -> Result<Json, JsonError> {
        output::message_to_json(self, options)
    }

    fn merge_json(&mut self, json: &Json, options: &ParseOptions) -> Result<(), JsonError> {
        input::merge_message(self, json, options)
    }
}

/// The JSON of a message.
pub fn to_string<M: JsonMessage>(message: &M) -> Result<String, JsonError> {
    to_string_with_options(message, &PrintOptions::default())
}

pub fn to_string_with_options<M: JsonMessage>(
    message: &M,
    options: &PrintOptions,
) -> Result<String, JsonError> {
    Ok(message.to_json(options)?.to_compact())
}

/// Reads a message.
pub fn from_str<M: JsonMessage>(text: &str) -> Result<M, JsonError> {
    from_str_with_options(text, &ParseOptions::default())
}

pub fn from_str_with_options<M: JsonMessage>(
    text: &str,
    options: &ParseOptions,
) -> Result<M, JsonError> {
    let json = Json::parse(text, options.recursion_limit)?;
    from_json(&json, options)
}

fn from_json<M: JsonMessage>(json: &Json, options: &ParseOptions) -> Result<M, JsonError> {
    let mut message = M::default();
    message.merge_json(json, options)?;
    if !options.allow_partial {
        message::check_initialized(&message).map_err(|error| JsonError::new(error.to_string()))?;
    }
    Ok(message)
}

/// For `serde::Serialize` of messages.
pub fn serialize<M: JsonMessage, S: serde::Serializer>(
    message: &M,
    serializer: S,
) -> Result<S::Ok, S::Error> {
    let json = message.to_json(&PrintOptions::default());
    let json = json.map_err(serde::ser::Error::custom)?;
    serde::Serialize::serialize(&json, serializer)
}

/// For `serde::Deserialize` of messages.
pub fn deserialize<'de, M: JsonMessage, D: serde::Deserializer<'de>>(
    deserializer: D,
) -> Result<M, D::Error> {
    let json: Json = serde::Deserialize::deserialize(deserializer)?;
    from_json(&json, &ParseOptions::default()).map_err(serde::de::Error::custom)
}
