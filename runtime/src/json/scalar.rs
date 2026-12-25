//! Numbers and bytes.

use super::{value, Json, JsonError};

/// The value of a number without a fraction, also if it is written as `1.0`
/// or `1e3`. `None` if it has a fraction or does not fit.
fn parse_integer(text: &str) -> Option<i128> {
    let (mantissa, exponent) = match text.split_once(['e', 'E']) {
        Some((mantissa, exponent)) => (mantissa, exponent.parse::<i32>().ok()?),
        None => (text, 0),
    };
    let (sign, digits) = match mantissa.strip_prefix('-') {
        Some(digits) => (-1, digits),
        None => (1, mantissa),
    };
    let (whole, fraction) = digits.split_once('.').unwrap_or((digits, ""));
    let digits = format!("{whole}{fraction}");
    let significant = digits.trim_end_matches('0');
    if significant.is_empty() {
        return Some(0);
    }
    let removed_zeros = i32::try_from(digits.len() - significant.len()).ok()?;
    let fraction_length = i32::try_from(fraction.len()).ok()?;
    let exponent = exponent
        .checked_add(removed_zeros)?
        .checked_sub(fraction_length)?;
    let scale = 10i128.checked_pow(u32::try_from(exponent).ok()?)?;
    let value = significant.parse::<i128>().ok()?.checked_mul(scale)?;
    Some(sign * value)
}

/// The text of a number, which may be in quotes.
fn number_text(json: &Json) -> Result<&str, JsonError> {
    match json {
        Json::Number(text) => Ok(text),
        Json::String(text) if value::is_number(text) => Ok(text),
        Json::String(text) => Err(JsonError::new(format!("{text:?} is not a number"))),
        json => Err(JsonError::expected("a number", json)),
    }
}

pub(super) fn integer<T: TryFrom<i128>>(json: &Json) -> Result<T, JsonError> {
    integer_from_text(number_text(json)?)
}

fn integer_from_text<T: TryFrom<i128>>(text: &str) -> Result<T, JsonError> {
    let value = parse_integer(text).and_then(|value| T::try_from(value).ok());
    let type_name = std::any::type_name::<T>();
    value.ok_or_else(|| JsonError::new(format!("{text} is not in the range of {type_name}")))
}

/// Keys of maps are always strings.
pub(super) fn integer_key<T: TryFrom<i128>>(text: &str) -> Result<T, JsonError> {
    if !value::is_number(text) {
        return Err(JsonError::new(format!("{text:?} is not a number")));
    }
    integer_from_text(text)
}

const NAN: &str = "NaN";
const INFINITY: &str = "Infinity";
const NEGATIVE_INFINITY: &str = "-Infinity";

/// `f32` and `f64`.
pub(super) trait Float: Copy + std::str::FromStr + std::fmt::Debug + Into<f64> {
    const NAN: Self;
    const INFINITY: Self;
    const NEGATIVE_INFINITY: Self;
}

macro_rules! float {
    ($($type:ident)*) => {
        $(
            impl Float for $type {
                const NAN: Self = $type::NAN;
                const INFINITY: Self = $type::INFINITY;
                const NEGATIVE_INFINITY: Self = $type::NEG_INFINITY;
            }
        )*
    };
}

float!(f32 f64);

pub(super) fn float<T: Float>(json: &Json) -> Result<T, JsonError> {
    if let Json::String(text) = json {
        match text.as_str() {
            NAN => return Ok(T::NAN),
            INFINITY => return Ok(T::INFINITY),
            NEGATIVE_INFINITY => return Ok(T::NEGATIVE_INFINITY),
            _ => {}
        }
    }
    let text = number_text(json)?;
    let value = text.parse::<T>().ok();
    let value = value.filter(|value| (*value).into().is_finite());
    value.ok_or_else(|| JsonError::new(format!("{text} is out of range")))
}

pub(super) fn float_to_json<T: Float>(value: T) -> Json {
    let wide: f64 = value.into();
    if wide.is_nan() {
        return Json::String(NAN.to_string());
    }
    if wide.is_infinite() {
        let text = if wide > 0.0 {
            INFINITY
        } else {
            NEGATIVE_INFINITY
        };
        return Json::String(text.to_string());
    }
    // The shortest text that is read as the same value.
    let text = format!("{value:?}");
    let text = text.strip_suffix(".0").unwrap_or(&text);
    Json::Number(text.to_string())
}

const BASE64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

pub(super) fn base64_encode(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len().div_ceil(3) * 4);
    for chunk in bytes.chunks(3) {
        let mut group = [0; 3];
        group[..chunk.len()].copy_from_slice(chunk);
        let bits = u32::from_be_bytes([0, group[0], group[1], group[2]]);
        for i in 0..4 {
            let index = (bits >> (18 - 6 * i)) & 63;
            let is_padding = i > chunk.len();
            let c = if is_padding {
                b'='
            } else {
                BASE64[index as usize]
            };
            out.push(char::from(c));
        }
    }
    out
}

/// Reads the standard and the URL-safe alphabet, with or without padding.
pub(super) fn base64_decode(text: &str) -> Result<Vec<u8>, JsonError> {
    let error = || JsonError::new("invalid base64");
    let digits = text.trim_end_matches('=');
    let padding = text.len() - digits.len();
    let has_valid_padding = padding == 0 || (padding <= 2 && text.len().is_multiple_of(4));
    if digits.len() % 4 == 1 || !has_valid_padding {
        return Err(error());
    }
    let mut out = Vec::with_capacity(digits.len() * 3 / 4);
    for chunk in digits.as_bytes().chunks(4) {
        let mut bits = 0u32;
        for i in 0..4 {
            let value = match chunk.get(i) {
                Some(c) => base64_value(*c).ok_or_else(error)?,
                None => 0,
            };
            bits = bits << 6 | u32::from(value);
        }
        let [_, bytes @ ..] = bits.to_be_bytes();
        out.extend_from_slice(&bytes[..chunk.len() - 1]);
    }
    Ok(out)
}

fn base64_value(c: u8) -> Option<u8> {
    match c {
        b'A'..=b'Z' => Some(c - b'A'),
        b'a'..=b'z' => Some(c - b'a' + 26),
        b'0'..=b'9' => Some(c - b'0' + 52),
        b'+' | b'-' => Some(62),
        b'/' | b'_' => Some(63),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn integers_can_have_exponents() {
        // Arrange
        let texts = ["1", "-0", "1.0", "1e3", "12.50e1", "100e-2", "1.5", "1e-1"];

        // Act
        let values = texts.map(parse_integer);

        // Assert
        let expected = [
            Some(1),
            Some(0),
            Some(1),
            Some(1000),
            Some(125),
            Some(1),
            None,
            None,
        ];
        assert_eq!(values, expected);
    }

    #[test]
    fn huge_exponents_are_out_of_range() {
        // Arrange
        let json = Json::Number("1e2147483647".to_string());

        // Act
        let value = integer::<i64>(&json);

        // Assert
        assert!(value.is_err());
    }

    #[test]
    fn limits_of_integers() {
        // Arrange
        let max = Json::String("18446744073709551615".to_string());
        let too_large = Json::Number("18446744073709551616".to_string());

        // Act
        let values = [integer::<u64>(&max), integer::<u64>(&too_large)];

        // Assert
        assert_eq!(values[0], Ok(u64::MAX));
        assert!(values[1].is_err());
    }

    #[test]
    fn floats_print_the_shortest_text() {
        // Arrange
        let values = [1.0, -0.0, 0.1, 1e300, f64::NEG_INFINITY];

        // Act
        let texts = values.map(|value| float_to_json(value).to_compact());

        // Assert
        assert_eq!(texts, ["1", "-0", "0.1", "1e300", "\"-Infinity\""]);
    }

    #[test]
    fn floats_must_fit() {
        // Arrange
        let json = Json::Number("3.5e38".to_string());

        // Act
        let values = (float::<f32>(&json).is_ok(), float::<f64>(&json).is_ok());

        // Assert
        assert_eq!(values, (false, true));
    }

    #[test]
    fn base64_round_trip() {
        // Arrange
        let inputs: [&[u8]; 4] = [b"", b"a", b"ab", b"\xff\xfe\xfd"];

        // Act
        let texts = inputs.map(base64_encode);

        // Assert
        assert_eq!(texts, ["", "YQ==", "YWI=", "//79"]);
        let decoded = texts.map(|text| base64_decode(&text).unwrap());
        assert_eq!(decoded, inputs);
    }

    #[test]
    fn base64_accepts_other_forms() {
        // Arrange
        let texts = ["YQ", "__79", "YQ=", "Y", "Y?=="];

        // Act
        let values = texts.map(|text| base64_decode(text).ok());

        // Assert
        let a = Some(b"a".to_vec());
        assert_eq!(values, [a, Some(vec![255, 254, 253]), None, None, None]);
    }
}
