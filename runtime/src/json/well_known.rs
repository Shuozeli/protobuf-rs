//! Messages of `google.protobuf` with their own JSON format.
//!
//! The functions work on the values of the fields, as the messages themselves
//! are generated.

use std::collections::BTreeMap;

use super::input::{map_from_json, repeated_from_json};
use super::output::{map_to_json, repeated_to_json};
use super::{Json, JsonCodec, JsonError, JsonMessage, ParseOptions, PrintOptions};
use crate::codec::{Delimited, Double, Str};

fn string<'j>(json: &'j Json, what: &str) -> Result<&'j str, JsonError> {
    match json {
        Json::String(text) => Ok(text),
        json => Err(JsonError::expected(what, json)),
    }
}

// Timestamp and Duration

const NANOS_PER_SECOND: i32 = 1_000_000_000;
const SECONDS_PER_DAY: i64 = 24 * 60 * 60;

/// 0001-01-01T00:00:00Z
const MIN_TIMESTAMP: i64 = -62_135_596_800;
/// 9999-12-31T23:59:59Z
const MAX_TIMESTAMP: i64 = 253_402_300_799;
/// About 10,000 years.
const MAX_DURATION: i64 = 315_576_000_000;

/// A dot and 3, 6 or 9 digits, or nothing.
fn fraction_text(nanos: i32) -> String {
    match nanos {
        0 => String::new(),
        n if n % 1_000_000 == 0 => format!(".{:03}", n / 1_000_000),
        n if n % 1_000 == 0 => format!(".{:06}", n / 1_000),
        n => format!(".{n:09}"),
    }
}

fn is_digits(text: &str) -> bool {
    !text.is_empty() && text.bytes().all(|c| c.is_ascii_digit())
}

/// Nanoseconds from the digits after the dot.
fn parse_fraction(digits: &str) -> Option<i32> {
    if !is_digits(digits) || digits.len() > 9 {
        return None;
    }
    format!("{digits:0<9}").parse().ok()
}

/// Days since 1970-01-01 of a date in the Gregorian calendar.
fn days_from_date(year: i64, month: i64, day: i64) -> i64 {
    // Years start in March, so that the leap day is the last one.
    let year = if month <= 2 { year - 1 } else { year };
    let era = year.div_euclid(400);
    let year_of_era = year.rem_euclid(400);
    let day_of_year = (153 * ((month + 9) % 12) + 2) / 5 + day - 1;
    let day_of_era = year_of_era * 365 + year_of_era / 4 - year_of_era / 100 + day_of_year;
    era * 146_097 + day_of_era - 719_468
}

/// Year, month and day.
fn date_from_days(days: i64) -> (i64, i64, i64) {
    let days = days + 719_468;
    let era = days.div_euclid(146_097);
    let day_of_era = days.rem_euclid(146_097);
    let year_of_era =
        (day_of_era - day_of_era / 1_460 + day_of_era / 36_524 - day_of_era / 146_096) / 365;
    let day_of_year = day_of_era - (365 * year_of_era + year_of_era / 4 - year_of_era / 100);
    let shifted_month = (5 * day_of_year + 2) / 153;
    let day = day_of_year - (153 * shifted_month + 2) / 5 + 1;
    let month = (shifted_month + 2) % 12 + 1;
    let year = year_of_era + era * 400 + i64::from(month <= 2);
    (year, month, day)
}

pub fn timestamp_to_json(seconds: i64, nanos: i32) -> Result<Json, JsonError> {
    let is_valid = (MIN_TIMESTAMP..=MAX_TIMESTAMP).contains(&seconds)
        && (0..NANOS_PER_SECOND).contains(&nanos);
    if !is_valid {
        return Err(JsonError::new("the timestamp is out of range"));
    }
    let (year, month, day) = date_from_days(seconds.div_euclid(SECONDS_PER_DAY));
    let time = seconds.rem_euclid(SECONDS_PER_DAY);
    let (hour, minute, second) = (time / 3600, time / 60 % 60, time % 60);
    let fraction = fraction_text(nanos);
    Ok(Json::String(format!(
        "{year:04}-{month:02}-{day:02}T{hour:02}:{minute:02}:{second:02}{fraction}Z"
    )))
}

/// Seconds and nanoseconds.
pub fn timestamp_from_json(json: &Json) -> Result<(i64, i32), JsonError> {
    let text = string(json, "a timestamp")?;
    let value = parse_timestamp(text);
    let value = value.filter(|(seconds, _)| (MIN_TIMESTAMP..=MAX_TIMESTAMP).contains(seconds));
    value.ok_or_else(|| JsonError::new(format!("{text:?} is not a valid timestamp")))
}

/// A number with a fixed count of digits, and the rest of the text.
fn take_number(text: &str, length: usize) -> Option<(i64, &str)> {
    let digits = text.get(..length).filter(|digits| is_digits(digits))?;
    Some((digits.parse().ok()?, &text[length..]))
}

/// Three numbers of the given lengths with separators.
fn take_numbers(text: &str, first_length: usize, separator: char) -> Option<([i64; 3], &str)> {
    let (first, rest) = take_number(text, first_length)?;
    let (second, rest) = take_number(rest.strip_prefix(separator)?, 2)?;
    let (third, rest) = take_number(rest.strip_prefix(separator)?, 2)?;
    Some(([first, second, third], rest))
}

fn parse_timestamp(text: &str) -> Option<(i64, i32)> {
    let ([year, month, day], rest) = take_numbers(text, 4, '-')?;
    let ([hour, minute, second], rest) = take_numbers(rest.strip_prefix('T')?, 2, ':')?;
    let days = days_from_date(year, month, day);
    // Dates that do not exist turn into others.
    let is_valid = (1..=12).contains(&month)
        && date_from_days(days) == (year, month, day)
        && hour < 24
        && minute < 60
        && second < 60;
    if !is_valid {
        return None;
    }
    let (nanos, zone) = match rest.strip_prefix('.') {
        Some(fraction) => {
            let end = fraction.find(|c: char| !c.is_ascii_digit())?;
            (parse_fraction(&fraction[..end])?, &fraction[end..])
        }
        None => (0, rest),
    };
    let offset = parse_zone(zone)?;
    let time = hour * 3600 + minute * 60 + second;
    Some((days * SECONDS_PER_DAY + time - offset, nanos))
}

/// Seconds that a time zone such as `Z` or `+08:00` is ahead of UTC.
fn parse_zone(text: &str) -> Option<i64> {
    if text == "Z" {
        return Some(0);
    }
    let (sign, rest) = match text.strip_prefix('-') {
        Some(rest) => (-1, rest),
        None => (1, text.strip_prefix('+')?),
    };
    let (hours, rest) = take_number(rest, 2)?;
    let (minutes, rest) = take_number(rest.strip_prefix(':')?, 2)?;
    let is_valid = hours < 24 && minutes < 60 && rest.is_empty();
    is_valid.then_some(sign * (hours * 3600 + minutes * 60))
}

pub fn duration_to_json(seconds: i64, nanos: i32) -> Result<Json, JsonError> {
    let has_two_signs = (seconds < 0 && nanos > 0) || (seconds > 0 && nanos < 0);
    let is_valid = (-MAX_DURATION..=MAX_DURATION).contains(&seconds)
        && (1 - NANOS_PER_SECOND..NANOS_PER_SECOND).contains(&nanos)
        && !has_two_signs;
    if !is_valid {
        return Err(JsonError::new("the duration is out of range"));
    }
    let sign = if seconds < 0 || nanos < 0 { "-" } else { "" };
    let (seconds, fraction) = (seconds.abs(), fraction_text(nanos.abs()));
    Ok(Json::String(format!("{sign}{seconds}{fraction}s")))
}

/// Seconds and nanoseconds.
pub fn duration_from_json(json: &Json) -> Result<(i64, i32), JsonError> {
    let text = string(json, "a duration")?;
    parse_duration(text).ok_or_else(|| JsonError::new(format!("{text:?} is not a valid duration")))
}

fn parse_duration(text: &str) -> Option<(i64, i32)> {
    let number = text.strip_suffix('s')?;
    let (sign, number) = match number.strip_prefix('-') {
        Some(number) => (-1, number),
        None => (1, number),
    };
    let (seconds, nanos) = match number.split_once('.') {
        Some((seconds, fraction)) => (seconds, parse_fraction(fraction)?),
        None => (number, 0),
    };
    let seconds = Some(seconds).filter(|digits| is_digits(digits))?;
    let seconds = seconds.parse::<i64>().ok()?;
    let is_valid = seconds <= MAX_DURATION;
    is_valid.then_some((i64::from(sign) * seconds, sign * nanos))
}

// FieldMask

pub fn field_mask_to_json(paths: &[String]) -> Result<Json, JsonError> {
    let paths = paths.iter().map(|path| {
        let camel = snake_to_camel(path);
        camel.ok_or_else(|| JsonError::new(format!("the path {path:?} cannot be written as JSON")))
    });
    let paths = paths.collect::<Result<Vec<_>, _>>()?;
    Ok(Json::String(paths.join(",")))
}

pub fn field_mask_from_json(json: &Json) -> Result<Vec<String>, JsonError> {
    let text = string(json, "a field mask")?;
    if text.is_empty() {
        return Ok(Vec::new());
    }
    let paths = text.split(',').map(|path| {
        let snake = camel_to_snake(path);
        snake.ok_or_else(|| JsonError::new(format!("invalid path {path:?}")))
    });
    paths.collect()
}

/// `None` if the result would not turn into the same path again.
fn snake_to_camel(path: &str) -> Option<String> {
    let mut out = String::with_capacity(path.len());
    let mut chars = path.chars();
    while let Some(c) = chars.next() {
        match c {
            '_' => {
                let next = chars.next().filter(char::is_ascii_lowercase)?;
                out.push(next.to_ascii_uppercase());
            }
            c if c.is_ascii_uppercase() => return None,
            c => out.push(c),
        }
    }
    Some(out)
}

fn camel_to_snake(path: &str) -> Option<String> {
    let mut out = String::with_capacity(path.len());
    for c in path.chars() {
        match c {
            '_' => return None,
            c if c.is_ascii_uppercase() => {
                out.push('_');
                out.push(c.to_ascii_lowercase());
            }
            c => out.push(c),
        }
    }
    Some(out)
}

// Wrappers such as Int32Value

pub fn wrapper_to_json<C: JsonCodec>(
    value: &C::Value,
    options: &PrintOptions,
) -> Result<Json, JsonError> {
    C::to_json(value, options)
}

pub fn wrapper_from_json<C: JsonCodec>(
    json: &Json,
    options: &ParseOptions,
) -> Result<C::Value, JsonError> {
    Ok(C::from_json(json, options)?.unwrap_or_default())
}

// Struct, Value and ListValue

pub fn struct_to_json<V: JsonMessage>(
    fields: &BTreeMap<String, V>,
    options: &PrintOptions,
) -> Result<Json, JsonError> {
    map_to_json::<Str, Delimited<V>>(fields, options)
}

pub fn struct_from_json<V: JsonMessage>(
    json: &Json,
    options: &ParseOptions,
) -> Result<BTreeMap<String, V>, JsonError> {
    map_from_json::<Str, Delimited<V>>(json, options)
}

pub fn list_to_json<V: JsonMessage>(
    values: &[V],
    options: &PrintOptions,
) -> Result<Json, JsonError> {
    repeated_to_json::<Delimited<V>>(values, options)
}

pub fn list_from_json<V: JsonMessage>(
    json: &Json,
    options: &ParseOptions,
) -> Result<Vec<V>, JsonError> {
    repeated_from_json::<Delimited<V>>(json, options)
}

/// The number of a `Value`, which cannot be infinite.
pub fn number_to_json(value: f64, options: &PrintOptions) -> Result<Json, JsonError> {
    if !value.is_finite() {
        return Err(JsonError::new("the number of a Value must be finite"));
    }
    Double::to_json(&value, options)
}

pub fn unset_value_error() -> JsonError {
    JsonError::new("the Value is not set")
}

/// JSON as one of the kinds of a `Value`.
pub enum ValueKind<S, L> {
    Null,
    Number(f64),
    String(String),
    Bool(bool),
    Struct(S),
    List(L),
}

pub fn value_from_json<S: JsonMessage, L: JsonMessage>(
    json: &Json,
    options: &ParseOptions,
) -> Result<ValueKind<S, L>, JsonError> {
    fn message<M: JsonMessage>(json: &Json, options: &ParseOptions) -> Result<M, JsonError> {
        let mut message = M::default();
        message.merge_json(json, options)?;
        Ok(message)
    }
    Ok(match json {
        Json::Null => ValueKind::Null,
        Json::Bool(value) => ValueKind::Bool(*value),
        Json::Number(_) => ValueKind::Number(wrapper_from_json::<Double>(json, options)?),
        Json::String(text) => ValueKind::String(text.clone()),
        Json::Array(_) => ValueKind::List(message(json, options)?),
        Json::Object(_) => ValueKind::Struct(message(json, options)?),
    })
}

// Any

const TYPE_FIELD: &str = "@type";
const VALUE_FIELD: &str = "value";

/// Full name of the message from a URL such as
/// `type.googleapis.com/google.protobuf.Duration`.
fn type_name(url: &str) -> Result<&str, JsonError> {
    let name = url.rsplit_once('/').map(|(_, name)| name);
    let name = name.filter(|name| !name.is_empty());
    name.ok_or_else(|| JsonError::new(format!("invalid type URL {url:?}")))
}

fn unknown_type(url: &str) -> JsonError {
    JsonError::new(format!("the type {url:?} is not in the registry"))
}

pub fn any_to_json(
    type_url: &str,
    value: &[u8],
    options: &PrintOptions,
) -> Result<Json, JsonError> {
    if type_url.is_empty() && value.is_empty() {
        return Ok(Json::Object(Vec::new()));
    }
    let message = options.registry.message(type_name(type_url)?);
    let message = message.ok_or_else(|| unknown_type(type_url))?;
    let Some(recursion_limit) = options.recursion_limit.checked_sub(1) else {
        return Err(JsonError::new("too many nested messages"));
    };
    let nested = PrintOptions {
        recursion_limit,
        ..options.clone()
    };
    let json = (message.to_json)(value, &nested)?;
    let type_field = (TYPE_FIELD.to_string(), Json::String(type_url.to_string()));
    let mut fields = vec![type_field];
    match json {
        Json::Object(message_fields) if !message.is_special => fields.extend(message_fields),
        json => fields.push((VALUE_FIELD.to_string(), json)),
    }
    Ok(Json::Object(fields))
}

/// The type URL and the encoded message.
pub fn any_from_json(json: &Json, options: &ParseOptions) -> Result<(String, Vec<u8>), JsonError> {
    let Json::Object(fields) = json else {
        return Err(JsonError::expected("an object", json));
    };
    if fields.is_empty() {
        return Ok(Default::default());
    }
    let (types, others): (Vec<_>, Vec<_>) = fields
        .iter()
        .cloned()
        .partition(|(name, _)| name == TYPE_FIELD);
    let [(_, type_url)] = types.as_slice() else {
        return Err(JsonError::new(format!("expected one field {TYPE_FIELD:?}")));
    };
    let type_url = string(type_url, "a type URL").map_err(|error| error.in_field(TYPE_FIELD))?;
    let message = options.registry.message(type_name(type_url)?);
    let message = message.ok_or_else(|| unknown_type(type_url))?;
    let value = if !message.is_special {
        (message.from_json)(&Json::Object(others), options)?
    } else {
        match others.as_slice() {
            [(name, value)] if name == VALUE_FIELD => (message.from_json)(value, options)?,
            _ => {
                let expected = format!("expected {TYPE_FIELD:?} and {VALUE_FIELD:?} only");
                return Err(JsonError::new(expected));
            }
        }
    };
    Ok((type_url.to_string(), value))
}

#[cfg(test)]
mod tests {
    use super::*;

    fn text(text: &str) -> Json {
        Json::String(text.to_string())
    }

    #[test]
    fn timestamps_round_trip() {
        // Arrange
        let texts = [
            "0001-01-01T00:00:00Z",
            "1969-12-31T23:59:59.999Z",
            "2000-02-29T12:34:56.000001Z",
            "9999-12-31T23:59:59.999999999Z",
        ];

        // Act
        let values = texts.map(|t| timestamp_from_json(&text(t)).unwrap());

        // Assert
        assert_eq!(values[1], (-1, 999_000_000));
        let printed = values.map(|(seconds, nanos)| timestamp_to_json(seconds, nanos).unwrap());
        assert_eq!(printed, texts.map(text));
    }

    #[test]
    fn timestamps_have_zones() {
        // Arrange
        let json = text("1970-01-01T08:00:00+08:00");

        // Act
        let value = timestamp_from_json(&json);

        // Assert
        assert_eq!(value, Ok((0, 0)));
    }

    #[test]
    fn invalid_timestamps() {
        // Arrange
        let texts = [
            "2001-02-29T00:00:00Z",
            "2001-13-01T00:00:00Z",
            "2001-01-01T24:00:00Z",
            "2001-01-01 00:00:00Z",
            "2001-01-01T00:00:00",
            "2001-01-01T00:00:00.Z",
            "2001-01-01T00:00:00.1234567890Z",
            "0001-01-01T00:00:00+01:00",
            "\u{661}001-01-01T00:00:00Z",
        ];

        // Act
        let accepted = texts.map(|t| timestamp_from_json(&text(t)).is_ok());

        // Assert
        assert_eq!(accepted, [false; 9]);
    }

    #[test]
    fn durations_round_trip() {
        // Arrange
        let texts = ["0s", "-0.500s", "1.000001s", "-315576000000.999999999s"];

        // Act
        let values = texts.map(|t| duration_from_json(&text(t)).unwrap());

        // Assert
        assert_eq!(values[1], (0, -500_000_000));
        let printed = values.map(|(seconds, nanos)| duration_to_json(seconds, nanos).unwrap());
        assert_eq!(printed, texts.map(text));
    }

    #[test]
    fn invalid_durations() {
        // Arrange
        let texts = ["1", "s", "1.s", "+1s", "1.5.5s", "315576000001s", "--1s"];

        // Act
        let accepted = texts.map(|t| duration_from_json(&text(t)).is_ok());

        // Assert
        assert_eq!(accepted, [false; 7]);
        assert!(duration_to_json(1, -1).is_err());
    }

    #[test]
    fn field_masks_use_camel_case() {
        // Arrange
        let paths = ["foo_bar".to_string(), "a.b_c".to_string()];

        // Act
        let json = field_mask_to_json(&paths).unwrap();

        // Assert
        assert_eq!(json, text("fooBar,a.bC"));
        assert_eq!(field_mask_from_json(&json), Ok(paths.to_vec()));
    }

    #[test]
    fn field_mask_paths_must_round_trip() {
        // Arrange
        let paths = ["fooBar", "foo__bar", "foo_3", "foo_"];

        // Act
        let accepted = paths.map(|path| field_mask_to_json(&[path.to_string()]).is_ok());

        // Assert
        assert_eq!(accepted, [false; 4]);
        assert!(field_mask_from_json(&text("foo_bar")).is_err());
    }
}
