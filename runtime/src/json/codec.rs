//! JSON of the values of each kind of field.

use super::scalar;
use super::{Json, JsonError, JsonMessage, ParseOptions, PrintOptions};
use crate::codec::{
    Bool, Boxed, Bytes, ClosedEnum, Codec, Delimited, Double, Fixed32, Fixed64, Float, Group,
    Int32, Int64, OpenEnum, Sfixed32, Sfixed64, Sint32, Sint64, Str, Uint32, Uint64,
};
use crate::enumeration::{EnumValue, Enumeration};

/// Codecs with a JSON format.
pub trait JsonCodec: Codec {
    /// Whether `null` is a value and not an unset field.
    const NULL_IS_VALUE: bool = false;

    fn to_json(value: &Self::Value, options: &PrintOptions) -> Result<Json, JsonError>;

    /// `None` for unknown names of enum values that are to be ignored.
    fn from_json(json: &Json, options: &ParseOptions) -> Result<Option<Self::Value>, JsonError>;
}

/// Codecs of the keys of maps, which are strings in JSON.
pub trait JsonKey: Codec {
    fn key_to_string(key: &Self::Value) -> String;
    fn key_from_str(text: &str) -> Result<Self::Value, JsonError>;
}

macro_rules! integers {
    ($json:expr; $($name:ident)*) => {
        $(
            impl JsonCodec for $name {
                fn to_json(value: &Self::Value, _options: &PrintOptions) -> Result<Json, JsonError> {
                    let to_json: fn(String) -> Json = $json;
                    Ok(to_json(value.to_string()))
                }

                fn from_json(
                    json: &Json,
                    _options: &ParseOptions,
                ) -> Result<Option<Self::Value>, JsonError> {
                    scalar::integer(json).map(Some)
                }
            }

            impl JsonKey for $name {
                fn key_to_string(key: &Self::Value) -> String {
                    key.to_string()
                }

                fn key_from_str(text: &str) -> Result<Self::Value, JsonError> {
                    scalar::integer_key(text)
                }
            }
        )*
    };
}

integers!(Json::Number; Int32 Uint32 Sint32 Fixed32 Sfixed32);
// Many JSON libraries read numbers as `double`, which is not enough for these.
integers!(Json::String; Int64 Uint64 Sint64 Fixed64 Sfixed64);

macro_rules! floats {
    ($($name:ident)*) => {
        $(
            impl JsonCodec for $name {
                fn to_json(value: &Self::Value, _options: &PrintOptions) -> Result<Json, JsonError> {
                    Ok(scalar::float_to_json(*value))
                }

                fn from_json(
                    json: &Json,
                    _options: &ParseOptions,
                ) -> Result<Option<Self::Value>, JsonError> {
                    scalar::float(json).map(Some)
                }
            }
        )*
    };
}

floats!(Float Double);

impl JsonCodec for Bool {
    fn to_json(value: &bool, _options: &PrintOptions) -> Result<Json, JsonError> {
        Ok(Json::Bool(*value))
    }

    fn from_json(json: &Json, _options: &ParseOptions) -> Result<Option<bool>, JsonError> {
        match json {
            Json::Bool(value) => Ok(Some(*value)),
            json => Err(JsonError::expected("a bool", json)),
        }
    }
}

impl JsonKey for Bool {
    fn key_to_string(key: &bool) -> String {
        key.to_string()
    }

    fn key_from_str(text: &str) -> Result<bool, JsonError> {
        let value = text.parse();
        value.map_err(|_| JsonError::new(format!("{text:?} is not a bool")))
    }
}

fn string(json: &Json) -> Result<&str, JsonError> {
    match json {
        Json::String(text) => Ok(text),
        json => Err(JsonError::expected("a string", json)),
    }
}

impl JsonCodec for Str {
    fn to_json(value: &String, _options: &PrintOptions) -> Result<Json, JsonError> {
        Ok(Json::String(value.clone()))
    }

    fn from_json(json: &Json, _options: &ParseOptions) -> Result<Option<String>, JsonError> {
        Ok(Some(string(json)?.to_string()))
    }
}

impl JsonKey for Str {
    fn key_to_string(key: &String) -> String {
        key.clone()
    }

    fn key_from_str(text: &str) -> Result<String, JsonError> {
        Ok(text.to_string())
    }
}

impl JsonCodec for Bytes {
    fn to_json(value: &Vec<u8>, _options: &PrintOptions) -> Result<Json, JsonError> {
        Ok(Json::String(scalar::base64_encode(value)))
    }

    fn from_json(json: &Json, _options: &ParseOptions) -> Result<Option<Vec<u8>>, JsonError> {
        scalar::base64_decode(string(json)?).map(Some)
    }
}

fn enum_to_json<E: Enumeration>(value: &EnumValue<E>, options: &PrintOptions) -> Json {
    if E::IS_NULL_VALUE {
        return Json::Null;
    }
    match value.known() {
        Some(known) if !options.enums_as_ints => Json::String(known.json_name().to_string()),
        _ => Json::Number(value.to_i32().to_string()),
    }
}

fn enum_from_json<E: Enumeration>(
    json: &Json,
    options: &ParseOptions,
) -> Result<Option<EnumValue<E>>, JsonError> {
    match json {
        Json::Null if E::IS_NULL_VALUE => Ok(Some(EnumValue::default())),
        Json::String(name) => match E::from_json_name(name) {
            Some(value) => Ok(Some(value.into())),
            None if options.ignore_unknown_fields => Ok(None),
            None => Err(JsonError::new(format!("unknown enum value {name:?}"))),
        },
        Json::Number(_) => Ok(Some(EnumValue::from(scalar::integer::<i32>(json)?))),
        json => Err(JsonError::expected("the name of an enum value", json)),
    }
}

impl<E: Enumeration> JsonCodec for OpenEnum<E> {
    const NULL_IS_VALUE: bool = E::IS_NULL_VALUE;

    fn to_json(value: &EnumValue<E>, options: &PrintOptions) -> Result<Json, JsonError> {
        Ok(enum_to_json(value, options))
    }

    fn from_json(json: &Json, options: &ParseOptions) -> Result<Option<EnumValue<E>>, JsonError> {
        enum_from_json(json, options)
    }
}

impl<E: Enumeration> JsonCodec for ClosedEnum<E> {
    fn to_json(value: &EnumValue<E>, options: &PrintOptions) -> Result<Json, JsonError> {
        Ok(enum_to_json(value, options))
    }

    fn from_json(json: &Json, options: &ParseOptions) -> Result<Option<EnumValue<E>>, JsonError> {
        match enum_from_json(json, options)? {
            Some(EnumValue::Unknown(number)) if !options.ignore_unknown_fields => {
                Err(JsonError::new(format!("unknown enum value {number}")))
            }
            value => Ok(value.filter(EnumValue::is_known)),
        }
    }
}

macro_rules! messages {
    ($($name:ident)*) => {
        $(
            impl<M: JsonMessage> JsonCodec for $name<M> {
                const NULL_IS_VALUE: bool = M::NULL_IS_VALUE;

                fn to_json(value: &M, options: &PrintOptions) -> Result<Json, JsonError> {
                    value.to_json(options)
                }

                fn from_json(json: &Json, options: &ParseOptions) -> Result<Option<M>, JsonError> {
                    let mut message = M::default();
                    message.merge_json(json, options)?;
                    Ok(Some(message))
                }
            }
        )*
    };
}

messages!(Delimited Group);

impl<C: JsonCodec> JsonCodec for Boxed<C> {
    const NULL_IS_VALUE: bool = C::NULL_IS_VALUE;

    fn to_json(value: &Box<C::Value>, options: &PrintOptions) -> Result<Json, JsonError> {
        C::to_json(value, options)
    }

    fn from_json(json: &Json, options: &ParseOptions) -> Result<Option<Box<C::Value>>, JsonError> {
        Ok(C::from_json(json, options)?.map(Box::new))
    }
}
