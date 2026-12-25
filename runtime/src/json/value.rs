//! JSON text: a tree of values, a strict parser and a printer.

use std::fmt::Write;

use super::JsonError;

/// A JSON value. Numbers keep their text, so that no digits get lost.
#[derive(Debug, Clone, PartialEq)]
pub enum Json {
    Null,
    Bool(bool),
    Number(String),
    String(String),
    Array(Vec<Json>),
    /// In the order of the text, with repeated names.
    Object(Vec<(String, Json)>),
}

impl Json {
    /// Reads JSON as RFC 8259 defines it, without extensions.
    ///
    /// Arrays and objects can be nested up to the limit.
    pub fn parse(text: &str, recursion_limit: u32) -> Result<Json, JsonError> {
        let mut parser = Parser { text, pos: 0 };
        let value = parser.value(recursion_limit)?;
        parser.skip_whitespace();
        if parser.pos < text.len() {
            return Err(parser.error("unexpected text after the value"));
        }
        Ok(value)
    }

    /// What the value is, for messages.
    pub fn kind(&self) -> &'static str {
        match self {
            Json::Null => "null",
            Json::Bool(_) => "a bool",
            Json::Number(_) => "a number",
            Json::String(_) => "a string",
            Json::Array(_) => "an array",
            Json::Object(_) => "an object",
        }
    }

    /// The value as text without whitespace.
    pub fn to_compact(&self) -> String {
        let mut out = String::new();
        self.print(&mut out, None);
        out
    }

    /// The value as text with one field per line.
    pub fn to_pretty(&self) -> String {
        let mut out = String::new();
        self.print(&mut out, Some(0));
        out.push('\n');
        out
    }

    /// `depth` is set for output with one value per line.
    fn print(&self, out: &mut String, depth: Option<usize>) {
        match self {
            Json::Null => out.push_str("null"),
            Json::Bool(value) => out.push_str(if *value { "true" } else { "false" }),
            Json::Number(text) => out.push_str(text),
            Json::String(text) => print_string(text, out),
            Json::Array(values) => print_list(out, depth, ['[', ']'], values, |value, out, d| {
                value.print(out, d);
            }),
            Json::Object(fields) => {
                print_list(out, depth, ['{', '}'], fields, |(name, value), out, d| {
                    print_string(name, out);
                    out.push_str(if d.is_some() { ": " } else { ":" });
                    value.print(out, d);
                });
            }
        }
    }
}

fn new_line(out: &mut String, depth: Option<usize>) {
    if let Some(depth) = depth {
        out.push('\n');
        out.extend(std::iter::repeat_n(' ', depth));
    }
}

fn print_list<T>(
    out: &mut String,
    depth: Option<usize>,
    [open, close]: [char; 2],
    values: &[T],
    print: impl Fn(&T, &mut String, Option<usize>),
) {
    out.push(open);
    let inner = depth.map(|depth| depth + 1);
    for (i, value) in values.iter().enumerate() {
        if i > 0 {
            out.push(',');
        }
        new_line(out, inner);
        print(value, out, inner);
    }
    if !values.is_empty() {
        new_line(out, depth);
    }
    out.push(close);
}

fn print_string(text: &str, out: &mut String) {
    out.push('"');
    for c in text.chars() {
        match c {
            '"' => out.push_str("\\\""),
            '\\' => out.push_str("\\\\"),
            '\n' => out.push_str("\\n"),
            '\r' => out.push_str("\\r"),
            '\t' => out.push_str("\\t"),
            // Safe inside of HTML and JavaScript, as in the official output.
            '<' | '>' | '\u{7f}' | '\u{2028}' | '\u{2029}' => push_escape(c, out),
            c if c < ' ' => push_escape(c, out),
            c => out.push(c),
        }
    }
    out.push('"');
}

fn push_escape(c: char, out: &mut String) {
    write!(out, "\\u{:04x}", u32::from(c)).expect("writing to a string cannot fail");
}

/// Whether the whole text is a JSON number.
pub(super) fn is_number(text: &str) -> bool {
    let mut parser = Parser { text, pos: 0 };
    parser.number().is_ok() && parser.pos == text.len()
}

struct Parser<'a> {
    text: &'a str,
    pos: usize,
}

impl Parser<'_> {
    fn error(&self, message: &str) -> JsonError {
        let before = &self.text[..self.pos];
        let line = before.matches('\n').count() + 1;
        let column = before.chars().rev().take_while(|c| *c != '\n').count() + 1;
        JsonError::new(format!("{line}:{column}: {message}"))
    }

    fn peek(&self) -> Option<u8> {
        self.text.as_bytes().get(self.pos).copied()
    }

    fn skip_whitespace(&mut self) {
        while matches!(self.peek(), Some(b' ' | b'\t' | b'\n' | b'\r')) {
            self.pos += 1;
        }
    }

    /// Skips whitespace and a character, if it comes next.
    fn take(&mut self, c: u8) -> bool {
        self.skip_whitespace();
        let found = self.peek() == Some(c);
        if found {
            self.pos += 1;
        }
        found
    }

    fn expect(&mut self, c: u8) -> Result<(), JsonError> {
        if self.take(c) {
            return Ok(());
        }
        Err(self.error(&format!("expected '{}'", char::from(c))))
    }

    fn value(&mut self, recursion_limit: u32) -> Result<Json, JsonError> {
        self.skip_whitespace();
        match self.peek() {
            Some(b'"') => self.string().map(Json::String),
            Some(b'-' | b'0'..=b'9') => self.number(),
            Some(b'[' | b'{') => {
                let Some(limit) = recursion_limit.checked_sub(1) else {
                    return Err(self.error("too many nested values"));
                };
                if self.take(b'[') {
                    self.array(limit)
                } else {
                    self.object(limit)
                }
            }
            _ => self.word(),
        }
    }

    fn word(&mut self) -> Result<Json, JsonError> {
        let words = [
            ("null", Json::Null),
            ("true", Json::Bool(true)),
            ("false", Json::Bool(false)),
        ];
        for (word, value) in words {
            if self.text[self.pos..].starts_with(word) {
                self.pos += word.len();
                return Ok(value);
            }
        }
        Err(self.error("expected a value"))
    }

    /// Starts after the bracket.
    fn array(&mut self, recursion_limit: u32) -> Result<Json, JsonError> {
        let mut values = Vec::new();
        if self.take(b']') {
            return Ok(Json::Array(values));
        }
        loop {
            values.push(self.value(recursion_limit)?);
            if self.take(b']') {
                return Ok(Json::Array(values));
            }
            self.expect(b',')?;
        }
    }

    /// Starts before the brace.
    fn object(&mut self, recursion_limit: u32) -> Result<Json, JsonError> {
        self.expect(b'{')?;
        let mut fields = Vec::new();
        if self.take(b'}') {
            return Ok(Json::Object(fields));
        }
        loop {
            self.skip_whitespace();
            if self.peek() != Some(b'"') {
                return Err(self.error("expected a name in quotes"));
            }
            let name = self.string()?;
            self.expect(b':')?;
            fields.push((name, self.value(recursion_limit)?));
            if self.take(b'}') {
                return Ok(Json::Object(fields));
            }
            self.expect(b',')?;
        }
    }

    fn digits(&mut self) -> Result<(), JsonError> {
        let start = self.pos;
        while matches!(self.peek(), Some(b'0'..=b'9')) {
            self.pos += 1;
        }
        if self.pos == start {
            return Err(self.error("expected a digit"));
        }
        Ok(())
    }

    fn number(&mut self) -> Result<Json, JsonError> {
        let start = self.pos;
        if self.peek() == Some(b'-') {
            self.pos += 1;
        }
        let has_leading_zero = self.peek() == Some(b'0');
        let digits = self.pos;
        self.digits()?;
        if has_leading_zero && self.pos - digits > 1 {
            return Err(self.error("a number cannot start with 0"));
        }
        if self.peek() == Some(b'.') {
            self.pos += 1;
            self.digits()?;
        }
        if matches!(self.peek(), Some(b'e' | b'E')) {
            self.pos += 1;
            if matches!(self.peek(), Some(b'+' | b'-')) {
                self.pos += 1;
            }
            self.digits()?;
        }
        Ok(Json::Number(self.text[start..self.pos].to_string()))
    }

    /// Starts at the first quote.
    fn string(&mut self) -> Result<String, JsonError> {
        self.pos += 1;
        let mut out = String::new();
        loop {
            let rest = &self.text[self.pos..];
            let special = rest.find(|c| c < ' ' || c == '"' || c == '\\');
            let Some(length) = special else {
                self.pos = self.text.len();
                return Err(self.error("a string does not end"));
            };
            out.push_str(&rest[..length]);
            self.pos += length;
            match self.peek() {
                Some(b'"') => {
                    self.pos += 1;
                    return Ok(out);
                }
                Some(b'\\') => {
                    self.pos += 1;
                    out.push(self.escape()?);
                }
                _ => return Err(self.error("control characters must be escaped")),
            }
        }
    }

    /// Starts after the backslash.
    fn escape(&mut self) -> Result<char, JsonError> {
        let c = self.peek();
        let c = match c {
            Some(b'"') => '"',
            Some(b'\\') => '\\',
            Some(b'/') => '/',
            Some(b'b') => '\u{8}',
            Some(b'f') => '\u{c}',
            Some(b'n') => '\n',
            Some(b'r') => '\r',
            Some(b't') => '\t',
            Some(b'u') => {
                self.pos += 1;
                return self.unicode_escape();
            }
            _ => return Err(self.error("unknown escape")),
        };
        self.pos += 1;
        Ok(c)
    }

    fn unicode_escape(&mut self) -> Result<char, JsonError> {
        let mut units = vec![self.four_hex_digits()?];
        if (0xD800..0xDC00).contains(&units[0]) && self.text[self.pos..].starts_with("\\u") {
            self.pos += 2;
            units.push(self.four_hex_digits()?);
        }
        match char::decode_utf16(units).collect::<Vec<_>>().as_slice() {
            [Ok(c)] => Ok(*c),
            _ => Err(self.error("invalid surrogate pair")),
        }
    }

    fn four_hex_digits(&mut self) -> Result<u16, JsonError> {
        let digits = self.text.get(self.pos..self.pos + 4);
        let digits = digits.filter(|d| d.bytes().all(|c| c.is_ascii_hexdigit()));
        let value = digits.and_then(|digits| u16::from_str_radix(digits, 16).ok());
        let value = value.ok_or_else(|| self.error("expected four hexadecimal digits"))?;
        self.pos += 4;
        Ok(value)
    }
}

impl serde::Serialize for Json {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        match self {
            Json::Null => serializer.serialize_unit(),
            Json::Bool(value) => serializer.serialize_bool(*value),
            Json::Number(text) => {
                if let Ok(value) = text.parse::<i64>() {
                    return serializer.serialize_i64(value);
                }
                if let Ok(value) = text.parse::<u64>() {
                    return serializer.serialize_u64(value);
                }
                let value = text.parse::<f64>().map_err(serde::ser::Error::custom)?;
                serializer.serialize_f64(value)
            }
            Json::String(text) => serializer.serialize_str(text),
            Json::Array(values) => serializer.collect_seq(values),
            Json::Object(fields) => {
                serializer.collect_map(fields.iter().map(|(name, value)| (name, value)))
            }
        }
    }
}

impl<'de> serde::Deserialize<'de> for Json {
    fn deserialize<D: serde::Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        deserializer.deserialize_any(JsonVisitor)
    }
}

struct JsonVisitor;

impl<'de> serde::de::Visitor<'de> for JsonVisitor {
    type Value = Json;

    fn expecting(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a JSON value")
    }

    fn visit_unit<E>(self) -> Result<Json, E> {
        Ok(Json::Null)
    }

    fn visit_none<E>(self) -> Result<Json, E> {
        Ok(Json::Null)
    }

    fn visit_some<D: serde::Deserializer<'de>>(self, deserializer: D) -> Result<Json, D::Error> {
        serde::Deserialize::deserialize(deserializer)
    }

    fn visit_bool<E>(self, value: bool) -> Result<Json, E> {
        Ok(Json::Bool(value))
    }

    fn visit_i64<E>(self, value: i64) -> Result<Json, E> {
        Ok(Json::Number(value.to_string()))
    }

    fn visit_u64<E>(self, value: u64) -> Result<Json, E> {
        Ok(Json::Number(value.to_string()))
    }

    fn visit_f64<E>(self, value: f64) -> Result<Json, E> {
        Ok(super::scalar::float_to_json(value))
    }

    fn visit_str<E>(self, value: &str) -> Result<Json, E> {
        Ok(Json::String(value.to_string()))
    }

    fn visit_string<E>(self, value: String) -> Result<Json, E> {
        Ok(Json::String(value))
    }

    fn visit_seq<A: serde::de::SeqAccess<'de>>(self, mut seq: A) -> Result<Json, A::Error> {
        let mut values = Vec::new();
        while let Some(value) = seq.next_element()? {
            values.push(value);
        }
        Ok(Json::Array(values))
    }

    fn visit_map<A: serde::de::MapAccess<'de>>(self, mut map: A) -> Result<Json, A::Error> {
        let mut fields = Vec::new();
        while let Some(field) = map.next_entry()? {
            fields.push(field);
        }
        Ok(Json::Object(fields))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(text: &str) -> Result<Json, String> {
        Json::parse(text, 3).map_err(|error| error.to_string())
    }

    #[test]
    fn values_print_as_they_were() {
        // Arrange
        let text = r#"{"a":[1.50,-2e+3,"x\"\\\n"],"a":{},"b":[null,true,false,[]]}"#;

        // Act
        let value = parse(text).unwrap();

        // Assert
        assert_eq!(value.to_compact(), text);
    }

    #[test]
    fn pretty_output_has_one_value_per_line() {
        // Arrange
        let value = parse(r#"{"a":[1,2],"b":{},"c":"d"}"#).unwrap();

        // Act
        let text = value.to_pretty();

        // Assert
        let expected = "{\n \"a\": [\n  1,\n  2\n ],\n \"b\": {},\n \"c\": \"d\"\n}\n";
        assert_eq!(text, expected);
    }

    #[test]
    fn escapes_are_decoded() {
        // Arrange
        let text = r#""\u00e9\ud83d\ude00\/\b""#;

        // Act
        let value = parse(text);

        // Assert
        assert_eq!(value, Ok(Json::String("\u{e9}\u{1f600}/\u{8}".to_string())));
    }

    #[test]
    fn invalid_text_is_an_error() {
        // Arrange
        let texts = [
            "",
            "01",
            "1.",
            "-",
            "+1",
            "nul",
            "[1,]",
            "{'a':1}",
            "{\"a\":1,}",
            "\"\\ud800\"",
            "\"\\udc00\"",
            "\"\n\"",
            "\"\\x\"",
            "\"abc",
            "1 2",
            "[[[[]]]]",
        ];

        // Act
        let accepted: Vec<&str> = texts.into_iter().filter(|t| parse(t).is_ok()).collect();

        // Assert
        assert_eq!(accepted, Vec::<&str>::new());
    }

    #[test]
    fn errors_say_where() {
        // Arrange
        let text = "{\n  \"a\": x}";

        // Act
        let error = parse(text).unwrap_err();

        // Assert
        assert_eq!(error, "2:8: expected a value");
    }
}
