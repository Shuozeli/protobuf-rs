//! Writes the fields of messages.

use std::collections::BTreeMap;

use super::{Json, JsonCodec, JsonError, JsonKey, JsonMessage, PrintOptions};
use crate::codec::Implicit;

/// The fields of an object.
pub struct OutputFields<'o> {
    options: &'o PrintOptions,
    fields: Vec<(String, Json)>,
}

/// Both names of a field: for JSON, and as in the `.proto` file.
type Names = [&'static str; 2];

impl OutputFields<'_> {
    fn push(&mut self, [json_name, proto_name]: Names, value: Json) {
        let name = if self.options.preserve_proto_field_names {
            proto_name
        } else {
            json_name
        };
        self.fields.push((name.to_string(), value));
    }

    /// A field that does not say whether it is set.
    pub fn implicit<C: JsonCodec + Implicit>(
        &mut self,
        names: Names,
        value: &C::Value,
    ) -> Result<(), JsonError> {
        if C::is_default(value) && !self.options.always_print_fields_without_presence {
            return Ok(());
        }
        self.optional::<C>(names, Some(value))
    }

    /// A field that says whether it is set.
    pub fn optional<C: JsonCodec>(
        &mut self,
        names: Names,
        value: Option<&C::Value>,
    ) -> Result<(), JsonError> {
        if let Some(value) = value {
            let json = C::to_json(value, self.options);
            self.push(names, json.map_err(|error| error.in_field(names[1]))?);
        }
        Ok(())
    }

    pub fn repeated<C: JsonCodec>(
        &mut self,
        names: Names,
        values: &[C::Value],
    ) -> Result<(), JsonError> {
        if values.is_empty() && !self.options.always_print_fields_without_presence {
            return Ok(());
        }
        let json = repeated_to_json::<C>(values, self.options);
        self.push(names, json.map_err(|error| error.in_field(names[1]))?);
        Ok(())
    }

    pub fn map<K: JsonKey, V: JsonCodec>(
        &mut self,
        names: Names,
        map: &BTreeMap<K::Value, V::Value>,
    ) -> Result<(), JsonError> {
        if map.is_empty() && !self.options.always_print_fields_without_presence {
            return Ok(());
        }
        let json = map_to_json::<K, V>(map, self.options);
        self.push(names, json.map_err(|error| error.in_field(names[1]))?);
        Ok(())
    }
}

pub(super) fn repeated_to_json<C: JsonCodec>(
    values: &[C::Value],
    options: &PrintOptions,
) -> Result<Json, JsonError> {
    let values = values.iter().enumerate().map(|(i, value)| {
        let json = C::to_json(value, options);
        json.map_err(|error| error.at(i))
    });
    values.collect::<Result<_, _>>().map(Json::Array)
}

pub(super) fn map_to_json<K: JsonKey, V: JsonCodec>(
    map: &BTreeMap<K::Value, V::Value>,
    options: &PrintOptions,
) -> Result<Json, JsonError> {
    let entries = map.iter().map(|(key, value)| {
        let key = K::key_to_string(key);
        match V::to_json(value, options) {
            Ok(json) => Ok((key, json)),
            Err(error) => Err(error.at(key)),
        }
    });
    entries.collect::<Result<_, _>>().map(Json::Object)
}

pub(super) fn message_to_json<M: JsonMessage>(
    message: &M,
    options: &PrintOptions,
) -> Result<Json, JsonError> {
    let mut out = OutputFields {
        options,
        fields: Vec::new(),
    };
    message.print_fields(&mut out)?;
    for extension in options.registry.extensions_of(M::full_name()) {
        let name = format!("[{}]", extension.name());
        let json = extension.to_json(message.unknown_fields(), options);
        if let Some(json) = json.map_err(|error| error.in_field(&name))? {
            out.fields.push((name, json));
        }
    }
    Ok(Json::Object(out.fields))
}
