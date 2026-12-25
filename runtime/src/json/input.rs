//! Reads the fields of messages.

use std::collections::btree_map::Entry;
use std::collections::{BTreeMap, HashSet};

use super::{Json, JsonCodec, JsonError, JsonKey, JsonMessage, ParseOptions};
use crate::message_field::{DefaultInstance, MessageField};

/// A field of an object.
pub struct InputField<'a> {
    pub name: &'a str,
    pub value: &'a Json,
    pub options: &'a ParseOptions,
}

impl InputField<'_> {
    /// `None` if the field is not set, also if it has to be ignored.
    fn read<C: JsonCodec>(&self) -> Result<Option<C::Value>, JsonError> {
        if *self.value == Json::Null && !C::NULL_IS_VALUE {
            return Ok(None);
        }
        C::from_json(self.value, self.options)
    }

    /// A field that does not say whether it is set.
    pub fn implicit<C: JsonCodec>(&self, target: &mut C::Value) -> Result<(), JsonError> {
        if let Some(value) = self.read::<C>()? {
            *target = value;
        }
        Ok(())
    }

    /// A field that says whether it is set.
    pub fn optional<C: JsonCodec>(&self, target: &mut Option<C::Value>) -> Result<(), JsonError> {
        if let Some(value) = self.read::<C>()? {
            *target = Some(value);
        }
        Ok(())
    }

    /// A message in a [`MessageField`].
    pub fn message<C: JsonCodec>(
        &self,
        target: &mut MessageField<C::Value>,
    ) -> Result<(), JsonError>
    where
        C::Value: DefaultInstance + 'static,
    {
        if let Some(value) = self.read::<C>()? {
            target.set(value);
        }
        Ok(())
    }

    /// A field of a oneof, of which only one can be there.
    pub fn one_of<C: JsonCodec, O>(
        &self,
        target: &mut Option<O>,
        wrap: impl FnOnce(C::Value) -> O,
    ) -> Result<(), JsonError> {
        if let Some(value) = self.read::<C>()? {
            if target.is_some() {
                return Err(JsonError::new("another field of the oneof is set"));
            }
            *target = Some(wrap(value));
        }
        Ok(())
    }

    pub fn repeated<C: JsonCodec>(&self, target: &mut Vec<C::Value>) -> Result<(), JsonError> {
        if *self.value == Json::Null {
            return Ok(());
        }
        target.extend(repeated_from_json::<C>(self.value, self.options)?);
        Ok(())
    }

    pub fn map<K: JsonKey, V: JsonCodec>(
        &self,
        target: &mut BTreeMap<K::Value, V::Value>,
    ) -> Result<(), JsonError>
    where
        K::Value: Ord,
    {
        if *self.value == Json::Null {
            return Ok(());
        }
        target.extend(map_from_json::<K, V>(self.value, self.options)?);
        Ok(())
    }
}

pub(super) fn repeated_from_json<C: JsonCodec>(
    json: &Json,
    options: &ParseOptions,
) -> Result<Vec<C::Value>, JsonError> {
    let Json::Array(values) = json else {
        return Err(JsonError::expected("an array", json));
    };
    let values = values.iter().enumerate().filter_map(|(i, value)| {
        let value = C::from_json(value, options).transpose()?;
        Some(value.map_err(|error| error.at(i)))
    });
    values.collect()
}

pub(super) fn map_from_json<K: JsonKey, V: JsonCodec>(
    json: &Json,
    options: &ParseOptions,
) -> Result<BTreeMap<K::Value, V::Value>, JsonError>
where
    K::Value: Ord,
{
    let Json::Object(entries) = json else {
        return Err(JsonError::expected("an object", json));
    };
    let mut map = BTreeMap::new();
    for (name, value) in entries {
        let key = K::key_from_str(name).map_err(|error| error.at(name))?;
        let value = V::from_json(value, options).map_err(|error| error.at(name))?;
        let Some(value) = value else {
            continue;
        };
        match map.entry(key) {
            Entry::Vacant(entry) => entry.insert(value),
            Entry::Occupied(_) => return Err(JsonError::new("the key is repeated").at(name)),
        };
    }
    Ok(map)
}

pub(super) fn merge_message<M: JsonMessage>(
    message: &mut M,
    json: &Json,
    options: &ParseOptions,
) -> Result<(), JsonError> {
    let Json::Object(fields) = json else {
        return Err(JsonError::expected("an object", json));
    };
    let mut seen = HashSet::new();
    for (name, value) in fields {
        let field = InputField {
            name,
            value,
            options,
        };
        let known = merge_field(message, &field).map_err(|error| error.in_field(name))?;
        match known {
            Some(name) if !seen.insert(name) => {
                return Err(JsonError::new("the field is repeated").in_field(name));
            }
            None if !options.ignore_unknown_fields => {
                return Err(JsonError::new("the field does not exist").in_field(name));
            }
            _ => {}
        }
    }
    Ok(())
}

/// Reads a field or an extension. Returns the name, or `None` if it does not
/// exist.
fn merge_field<M: JsonMessage>(
    message: &mut M,
    field: &InputField,
) -> Result<Option<&'static str>, JsonError> {
    let extension = field.name.strip_prefix('[');
    let Some(name) = extension.and_then(|name| name.strip_suffix(']')) else {
        return message.merge_json_field(field);
    };
    let mut extensions = field.options.registry.extensions_of(M::full_name());
    let Some(extension) = extensions.find(|extension| extension.name() == name) else {
        return Ok(None);
    };
    if *field.value != Json::Null {
        extension.merge_json(message.unknown_fields_mut(), field.value, field.options)?;
    }
    Ok(Some(extension.name()))
}
