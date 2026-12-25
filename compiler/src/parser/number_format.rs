//! Number and string formatting that matches what protoc writes.

/// Shortest of 15 or 17 significant digits that reads back as the same value,
/// in the style of C's `%g`.
pub fn simple_dtoa(value: f64) -> String {
    if let Some(name) = non_finite_name(value) {
        return name.to_string();
    }
    let short = format_general(value, 15);
    if short.parse() == Ok(value) {
        short
    } else {
        format_general(value, 17)
    }
}

/// [`simple_dtoa`] for `f32`, with 6 or 9 significant digits.
pub fn simple_ftoa(value: f32) -> String {
    if let Some(name) = non_finite_name(f64::from(value)) {
        return name.to_string();
    }
    let short = format_general(f64::from(value), 6);
    if short.parse() == Ok(value) {
        short
    } else {
        format_general(f64::from(value), 9)
    }
}

fn non_finite_name(value: f64) -> Option<&'static str> {
    if value.is_nan() {
        Some("nan")
    } else if value == f64::INFINITY {
        Some("inf")
    } else if value == f64::NEG_INFINITY {
        Some("-inf")
    } else {
        None
    }
}

/// C's `%.{precision}g`.
pub fn format_general(value: f64, precision: usize) -> String {
    let scientific = format!("{:.*e}", precision - 1, value);
    let Some((mantissa, exponent)) = scientific.split_once('e') else {
        return scientific;
    };
    let exponent: i32 = exponent.parse().unwrap_or(0);
    if exponent < -4 || exponent >= precision as i32 {
        let sign = if exponent < 0 { '-' } else { '+' };
        return format!(
            "{}e{sign}{:02}",
            strip_trailing_zeros(mantissa),
            exponent.abs()
        );
    }
    let decimals = (precision as i32 - 1 - exponent) as usize;
    strip_trailing_zeros(&format!("{value:.decimals$}")).to_string()
}

fn strip_trailing_zeros(text: &str) -> &str {
    if text.contains('.') {
        text.trim_end_matches('0').trim_end_matches('.')
    } else {
        text
    }
}

/// Escapes bytes for use inside a C string literal. Everything that is not
/// printable ASCII becomes a three-digit octal escape.
pub fn c_escape(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len());
    for &byte in bytes {
        match byte {
            b'\n' => out.push_str("\\n"),
            b'\r' => out.push_str("\\r"),
            b'\t' => out.push_str("\\t"),
            b'"' => out.push_str("\\\""),
            b'\'' => out.push_str("\\'"),
            b'\\' => out.push_str("\\\\"),
            b' '..=b'~' => out.push(byte as char),
            _ => out.push_str(&format!("\\{byte:03o}")),
        }
    }
    out
}

/// Like [`c_escape`], but with escapes such as `\x0a`. A hex digit after such an
/// escape is escaped too, because it would be read as part of it.
pub fn c_hex_escape(bytes: &[u8]) -> String {
    let mut out = String::with_capacity(bytes.len() * 2);
    let mut was_hex = false;
    for &byte in bytes {
        let is_hex = match byte {
            b'\n' | b'\r' | b'\t' | b'"' | b'\'' | b'\\' => false,
            b' '..=b'~' => was_hex && byte.is_ascii_hexdigit(),
            _ => true,
        };
        if is_hex {
            out.push_str(&format!("\\x{byte:02x}"));
        } else {
            out.push_str(&c_escape(&[byte]));
        }
        was_hex = is_hex;
    }
    out
}

/// Undoes [`c_escape`] and accepts the other escapes of C string literals.
/// Returns `None` for an invalid escape.
pub fn c_unescape(text: &str) -> Option<Vec<u8>> {
    let bytes = text.as_bytes();
    let mut out = Vec::with_capacity(bytes.len());
    let mut pos = 0;
    while pos < bytes.len() {
        if bytes[pos] != b'\\' {
            out.push(bytes[pos]);
            pos += 1;
            continue;
        }
        pos += 1;
        let escape = *bytes.get(pos)?;
        pos += 1;
        match escape {
            b'0'..=b'7' => {
                let mut value = u32::from(escape - b'0');
                for _ in 0..2 {
                    match bytes.get(pos) {
                        Some(digit @ b'0'..=b'7') => {
                            value = value * 8 + u32::from(digit - b'0');
                            pos += 1;
                        }
                        _ => break,
                    }
                }
                out.push(u8::try_from(value).ok()?);
            }
            b'x' | b'X' => {
                let len = bytes[pos..]
                    .iter()
                    .take_while(|c| c.is_ascii_hexdigit())
                    .count();
                let value = u32::from_str_radix(text.get(pos..pos + len)?, 16).ok()?;
                out.push(u8::try_from(value).ok()?);
                pos += len;
            }
            b'a' => out.push(0x07),
            b'b' => out.push(0x08),
            b'f' => out.push(0x0c),
            b'n' => out.push(b'\n'),
            b'r' => out.push(b'\r'),
            b't' => out.push(b'\t'),
            b'v' => out.push(0x0b),
            b'\\' | b'?' | b'\'' | b'"' => out.push(escape),
            b'u' | b'U' => {
                let len = if escape == b'u' { 4 } else { 8 };
                let value = u32::from_str_radix(text.get(pos..pos + len)?, 16).ok()?;
                let character = char::from_u32(value)?;
                out.extend_from_slice(character.encode_utf8(&mut [0; 4]).as_bytes());
                pos += len;
            }
            _ => return None,
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn hex_digits_after_a_hex_escape_are_escaped() {
        // Arrange
        let bytes = b"\x07a1g\xffz\nb'";

        // Act
        let text = c_hex_escape(bytes);

        // Assert
        assert_eq!(text, "\\x07\\x61\\x31g\\xffz\\nb\\'");
    }

    #[test]
    fn doubles_use_the_fewest_digits_that_round_trip() {
        // Arrange
        let cases = [
            (0.0, "0"),
            (-0.0, "-0"),
            (1.0, "1"),
            (0.1, "0.1"),
            (-1.5, "-1.5"),
            (1e15, "1e+15"),
            (123456789012345.0, "123456789012345"),
            (1e-5, "1e-05"),
            (1e100, "1e+100"),
            (0.1 + 0.2, "0.30000000000000004"),
            (f64::MAX, "1.7976931348623157e+308"),
            (f64::INFINITY, "inf"),
            (f64::NEG_INFINITY, "-inf"),
            (f64::NAN, "nan"),
        ];

        for (value, expected) in cases {
            // Act
            let text = simple_dtoa(value);

            // Assert
            assert_eq!(text, expected);
        }
    }

    #[test]
    fn floats_use_the_fewest_digits_that_round_trip() {
        // Arrange
        let cases = [
            (1.5, "1.5"),
            (0.1, "0.1"),
            (16777216.0, "16777216"),
            (1e10, "1e+10"),
            (f32::MAX, "3.40282347e+38"),
        ];

        for (value, expected) in cases {
            // Act
            let text = simple_ftoa(value);

            // Assert
            assert_eq!(text, expected);
        }
    }

    #[test]
    fn escaped_bytes_unescape_to_the_same_bytes() {
        // Arrange
        let bytes: Vec<u8> = (0..=255).collect();

        // Act
        let escaped = c_escape(&bytes);

        // Assert
        assert!(escaped.starts_with("\\000\\001"));
        assert!(escaped.contains("\\t\\n"));
        assert!(escaped.ends_with("\\377"));
        assert_eq!(c_unescape(&escaped), Some(bytes));
    }
}
