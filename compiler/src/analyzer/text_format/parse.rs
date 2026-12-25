use crate::parser::tokenizer::{
    is_identifier, parse_float, parse_integer, parse_string_append, CommentStyle, TokenKind,
    Tokenizer,
};
use std::borrow::Cow;

use crate::analyzer::dynamic::{DynamicMessage, Value};
use crate::analyzer::pool::*;

/// A message about invalid text. Lines and columns start at 0; the line is -1
/// when the message is not about one place.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TextError {
    pub line: i32,
    pub column: i32,
    pub message: String,
    pub is_warning: bool,
}

/// Looks up the names a text refers to.
pub trait TypeFinder {
    /// The pool the message types belong to.
    fn pool(&self) -> &DescriptorPool;

    fn find_extension(&mut self, message: MessageId, name: &str) -> Option<FieldId>;

    /// Type of the value of a `google.protobuf.Any`.
    fn find_any_type(&mut self, url_prefix: &str, name: &str) -> Option<MessageId>;
}

/// Parses a message. All errors and warnings are returned; the message is
/// `None` if there are errors.
pub fn parse(
    finder: &mut dyn TypeFinder,
    message_type: MessageId,
    text: &[u8],
) -> (Option<DynamicMessage>, Vec<TextError>) {
    let (message, mut errors) = parse_partial(finder, message_type, text);
    let Some(parsed) = message else {
        return (None, errors);
    };
    let missing = parsed.missing_required_fields(finder.pool());
    if missing.is_empty() {
        return (Some(parsed), errors);
    }
    errors.push(TextError {
        line: -1,
        column: 0,
        message: format!("Message missing required fields: {}", missing.join(", ")),
        is_warning: false,
    });
    (None, errors)
}

/// Like [`parse`], but accepts messages without some of their required fields.
pub fn parse_partial(
    finder: &mut dyn TypeFinder,
    message_type: MessageId,
    text: &[u8],
) -> (Option<DynamicMessage>, Vec<TextError>) {
    let mut input = Tokenizer::new(text);
    input.set_allow_f_after_float(true);
    input.set_comment_style(CommentStyle::Shell);
    input.advance();
    let mut parser = Parser { finder, input };
    let mut message = DynamicMessage::new(message_type);
    let is_ok = parser.parse_message(&mut message).is_ok() && !parser.input.has_errors();
    let errors = parser.input.take_diagnostics().into_iter();
    let errors = errors.map(|d| TextError {
        line: d.line,
        column: d.column,
        message: d.message,
        is_warning: d.is_warning,
    });
    (is_ok.then_some(message), errors.collect())
}

/// Parsing cannot continue. The reason has been reported.
struct Stop;

type Parsed<T> = Result<T, Stop>;

struct Parser<'a, 'f> {
    finder: &'f mut dyn TypeFinder,
    input: Tokenizer<'a>,
}

impl<'a> Parser<'a, '_> {
    fn error<T>(&mut self, message: impl Into<String>) -> Parsed<T> {
        let token = *self.input.current();
        self.input.error(token.line, token.column, message);
        Err(Stop)
    }

    fn text(&self) -> Cow<'a, str> {
        self.input.current_text_lossy()
    }

    fn at(&self, text: &str) -> bool {
        self.input.current_text() == text.as_bytes()
    }

    fn at_kind(&self, kind: TokenKind) -> bool {
        self.input.current().kind == kind
    }

    fn at_message_end(&self) -> bool {
        self.at(">") || self.at("}")
    }

    fn try_consume(&mut self, text: &str) -> bool {
        let is_match = self.at(text);
        if is_match {
            self.input.advance();
        }
        is_match
    }

    fn consume(&mut self, text: &str) -> Parsed<()> {
        if self.try_consume(text) {
            return Ok(());
        }
        let found = self.text();
        self.error(format!("Expected \"{text}\", found \"{found}\"."))
    }

    /// Runs `consume` so that whitespace after the token becomes a token too.
    fn before_whitespace<T>(&mut self, consume: impl FnOnce(&mut Self) -> T) -> T {
        self.input.set_report_whitespace(true);
        let result = consume(self);
        self.input.set_report_whitespace(false);
        result
    }

    fn try_consume_whitespace(&mut self) {
        if self.at_kind(TokenKind::Whitespace) {
            self.input.advance();
        }
    }

    fn try_consume_colon(&mut self) -> bool {
        let found = self.before_whitespace(|p| p.try_consume(":"));
        if found {
            self.try_consume_whitespace();
        }
        found
    }

    fn consume_separator(&mut self) {
        if !self.try_consume(";") {
            self.try_consume(",");
        }
    }

    fn parse_message(&mut self, message: &mut DynamicMessage) -> Parsed<()> {
        while !self.at_kind(TokenKind::End) {
            self.consume_field(message)?;
        }
        Ok(())
    }

    fn consume_nested_message(&mut self, message: &mut DynamicMessage) -> Parsed<()> {
        let delimiter = self.consume_message_start()?;
        while !self.at_message_end() {
            self.consume_field(message)?;
        }
        self.consume(delimiter)
    }

    fn consume_message_start(&mut self) -> Parsed<&'static str> {
        if self.try_consume("<") {
            return Ok(">");
        }
        self.consume("{")?;
        Ok("}")
    }

    fn consume_field(&mut self, message: &mut DynamicMessage) -> Parsed<()> {
        if self.at("[") {
            if let Some((type_url, value)) = any_fields(self.finder.pool(), message.message_type) {
                return self.consume_any(message, type_url, value);
            }
        }
        let (name, field) = if self.at("[") {
            self.consume_extension_name(message.message_type)?
        } else {
            self.consume_field_name(message.message_type)?
        };
        let Some(field) = field else {
            // A reserved name: skip the value.
            if self.try_consume_colon() && !self.at("{") && !self.at("<") {
                self.skip_value()?;
            } else {
                self.skip_message()?;
            }
            self.consume_separator();
            return Ok(());
        };

        let node = self.finder.pool()[field].clone();
        let options = node.settings.options.as_ref();
        if options.is_some_and(|o| o.deprecated == Some(true)) {
            let token = *self.input.current();
            let warning = format!("text format contains deprecated field \"{name}\"");
            self.input.warning(token.line, token.column, warning);
        }
        self.check_not_set(message, field, &node, &name)?;

        let is_message = node.value_kind() == ValueKind::Message;
        if is_message {
            self.try_consume_colon();
        } else {
            self.before_whitespace(|p| p.consume(":"))?;
            self.try_consume_whitespace();
        }
        if node.is_repeated() && self.try_consume("[") {
            if !self.try_consume("]") {
                loop {
                    self.consume_value(message, field, &node)?;
                    if self.try_consume("]") {
                        break;
                    }
                    self.consume(",")?;
                }
            }
        } else {
            self.consume_value(message, field, &node)?;
        }
        self.consume_separator();
        Ok(())
    }

    fn check_not_set(
        &mut self,
        message: &DynamicMessage,
        field: FieldId,
        node: &Field,
        name: &str,
    ) -> Parsed<()> {
        let pool = self.finder.pool();
        if !node.is_repeated() && message.has(pool, field) {
            return self.error(format!(
                "Non-repeated field \"{name}\" is specified multiple times."
            ));
        }
        let Some(oneof) = node.containing_oneof else {
            return Ok(());
        };
        let mut members = pool[oneof].fields.iter();
        let Some(other) = members.find(|other| message.get(pool, **other).is_some()) else {
            return Ok(());
        };
        let text = format!(
            "Field \"{name}\" is specified along with field \"{}\", another member of oneof \
             \"{}\".",
            pool[*other].name, pool[oneof].name
        );
        self.error(text)
    }

    fn consume_extension_name(
        &mut self,
        message_type: MessageId,
    ) -> Parsed<(String, Option<FieldId>)> {
        let (url_prefix, name) = self.consume_type_name()?;
        if !url_prefix.is_empty() {
            return self.error("Extension name contains \"/\"");
        }
        self.try_consume_whitespace();
        match self.finder.find_extension(message_type, &name) {
            Some(field) => Ok((name, Some(field))),
            None => {
                let message_name = self.finder.pool()[message_type].full_name.clone();
                self.error(format!(
                    "Extension \"{name}\" is not defined or is not an extension of \
                     \"{message_name}\"."
                ))
            }
        }
    }

    /// The field is `None` when the name is reserved.
    fn consume_field_name(&mut self, message_type: MessageId) -> Parsed<(String, Option<FieldId>)> {
        let name = self.before_whitespace(Self::consume_identifier)?;
        self.try_consume_whitespace();
        let pool = self.finder.pool();
        let field = pool.find_field_by_name(message_type, &name).or_else(|| {
            let lower = name.to_ascii_lowercase();
            let field = pool.find_field_by_name(message_type, &lower)?;
            let type_name = &pool[pool[field].message_type?].name;
            (pool.is_group_like(field) && *type_name == name).then_some(field)
        });
        let node = &pool[message_type];
        if field.is_none() && !node.reserved_names.contains(&name) {
            let text = format!(
                "Message type \"{}\" has no field named \"{name}\".",
                node.full_name
            );
            return self.error(text);
        }
        Ok((name, field))
    }

    fn consume_any(
        &mut self,
        message: &mut DynamicMessage,
        type_url: FieldId,
        value: FieldId,
    ) -> Parsed<()> {
        let (url_prefix, name) = self.consume_type_name()?;
        if url_prefix.is_empty() {
            return self.error("Type URL prefix is missing");
        }
        self.try_consume_whitespace();
        self.try_consume_colon();
        let url = format!("{url_prefix}{name}");
        let Some(value_type) = self.finder.find_any_type(&url_prefix, &name) else {
            return self.error(format!(
                "Could not find type \"{url}\" stored in google.protobuf.Any."
            ));
        };
        let mut content = DynamicMessage::new(value_type);
        self.consume_nested_message(&mut content)?;
        let pool = self.finder.pool();
        let missing = content.missing_required_fields(pool);
        if !missing.is_empty() {
            let text = format!(
                "Value of type \"{}\" stored in google.protobuf.Any has missing required fields: \
                 {}",
                pool[value_type].full_name,
                missing.join(", ")
            );
            return self.error(text);
        }
        if message.has(pool, type_url) || message.has(pool, value) {
            return self.error("Non-repeated Any specified multiple times.");
        }
        let bytes = content.to_bytes(pool);
        message.put(pool, type_url, Value::String(url.into_bytes()));
        message.put(pool, value, Value::String(bytes));
        self.consume_separator();
        Ok(())
    }

    /// Reads `[name]` or `[prefix/name]`. Returns the prefix with its slash,
    /// and the name.
    fn consume_type_name(&mut self) -> Parsed<(String, String)> {
        self.input.set_report_url_chars(true);
        self.input.advance();
        let mut text = String::new();
        while self.at_kind(TokenKind::UrlChars) {
            text.push_str(&self.text());
            self.input.advance();
        }
        self.input.set_report_url_chars(false);
        self.before_whitespace(|p| p.consume("]"))?;
        let (prefix, name) = match text.rfind('/') {
            Some(slash) => text.split_at(slash + 1),
            None => ("", text.as_str()),
        };
        if prefix == "/" {
            return self.error("Type URL prefix is empty");
        }
        if prefix.starts_with('/') {
            return self.error("Type URL starts with \"/\"");
        }
        for (i, _) in prefix.match_indices('%') {
            let escape = &prefix.as_bytes()[i..prefix.len().min(i + 3)];
            if escape.len() < 3 || !escape[1..].iter().all(u8::is_ascii_hexdigit) {
                let escape = String::from_utf8_lossy(escape).into_owned();
                return self.error(format!("Invalid percent encode, got: \"{escape}\""));
            }
        }
        if let Some(part) = name.split('.').find(|part| !is_identifier(part.as_bytes())) {
            return self.error(format!("Invalid identifier in type name, got: \"{part}\""));
        }
        Ok((prefix.to_string(), name.to_string()))
    }

    fn consume_identifier(&mut self) -> Parsed<String> {
        let text = self.text().into_owned();
        if !self.at_kind(TokenKind::Identifier) {
            return self.error(format!("Expected identifier, got: {text}"));
        }
        self.input.advance();
        Ok(text)
    }

    fn consume_value(
        &mut self,
        message: &mut DynamicMessage,
        id: FieldId,
        field: &Field,
    ) -> Parsed<()> {
        const MAX_INT32: u64 = i32::MAX as u64;
        const MAX_INT64: u64 = i64::MAX as u64;
        let value = match field.value_kind() {
            ValueKind::Message => {
                let message_type = field.message_type.unwrap_or(message.message_type);
                let mut content = DynamicMessage::new(message_type);
                self.consume_nested_message(&mut content)?;
                Value::Message(content)
            }
            ValueKind::Int32 => Value::Int32(self.consume_signed(MAX_INT32)? as i32),
            ValueKind::Int64 => Value::Int64(self.consume_signed(MAX_INT64)?),
            ValueKind::Uint32 => Value::Uint32(self.consume_unsigned(u64::from(u32::MAX))? as u32),
            ValueKind::Uint64 => Value::Uint64(self.consume_unsigned(u64::MAX)?),
            ValueKind::Float => Value::Float(self.consume_double()? as f32),
            ValueKind::Double => Value::Double(self.consume_double()?),
            ValueKind::String => Value::String(self.consume_string()?),
            ValueKind::Bool => Value::Bool(self.consume_bool(field)?),
            ValueKind::Enum => Value::Enum(self.consume_enum(id, field)?),
        };
        message.put(self.finder.pool(), id, value);
        Ok(())
    }

    fn consume_bool(&mut self, field: &Field) -> Parsed<bool> {
        if self.at_kind(TokenKind::Integer) {
            return Ok(self.consume_unsigned(1)? != 0);
        }
        let text = self.consume_identifier()?;
        match text.as_str() {
            "true" | "True" | "t" => Ok(true),
            "false" | "False" | "f" => Ok(false),
            _ => self.error(format!(
                "Invalid value for boolean field \"{}\". Value: \"{text}\".",
                field.name
            )),
        }
    }

    fn consume_enum(&mut self, id: FieldId, field: &Field) -> Parsed<i32> {
        let mut number = None;
        let text = if self.at_kind(TokenKind::Identifier) {
            self.consume_identifier()?
        } else if self.at("-") || self.at_kind(TokenKind::Integer) {
            let value = self.consume_signed(i32::MAX as u64)?;
            number = Some(value as i32);
            value.to_string()
        } else {
            let text = self.text();
            return self.error(format!("Expected integer or identifier, got: {text}"));
        };
        let pool = self.finder.pool();
        let value = field.enum_type.and_then(|enum_type| match number {
            Some(number) => pool.find_enum_value_by_number(enum_type, number),
            None => pool.find_enum_value_by_name(enum_type, &text),
        });
        match (value, number) {
            (Some(value), _) => Ok(pool[value].number),
            (None, Some(number)) if !pool.is_enum_field_closed(id) => Ok(number),
            _ => self.error(format!(
                "Unknown enumeration value of \"{text}\" for field \"{}\".",
                field.name
            )),
        }
    }

    fn consume_string(&mut self) -> Parsed<Vec<u8>> {
        if !self.at_kind(TokenKind::String) {
            let text = self.text();
            return self.error(format!("Expected string, got: {text}"));
        }
        let mut value = Vec::new();
        while self.at_kind(TokenKind::String) {
            parse_string_append(self.input.current_text(), &mut value);
            self.input.advance();
        }
        Ok(value)
    }

    fn consume_unsigned(&mut self, max: u64) -> Parsed<u64> {
        let text = self.text();
        if !self.at_kind(TokenKind::Integer) {
            return self.error(format!("Expected integer, got: {text}"));
        }
        let Some(value) = parse_integer(self.input.current_text(), max) else {
            return self.error(format!("Integer out of range ({text})"));
        };
        self.input.advance();
        Ok(value)
    }

    fn consume_signed(&mut self, max: u64) -> Parsed<i64> {
        if self.try_consume("-") {
            let value = self.consume_unsigned(max + 1)?;
            Ok((value as i64).wrapping_neg())
        } else {
            Ok(self.consume_unsigned(max)? as i64)
        }
    }

    fn consume_double(&mut self) -> Parsed<f64> {
        let is_negative = self.try_consume("-");
        let text = self.input.current_text();
        let value = match self.input.current().kind {
            TokenKind::Integer => {
                if text.len() > 1 && text[0] == b'0' {
                    let text = self.text();
                    return self.error(format!("Expect a decimal number, got: {text}"));
                }
                match parse_integer(text, u64::MAX) {
                    Some(value) => value as f64,
                    None => parse_float(text),
                }
            }
            TokenKind::Float => parse_float(text),
            TokenKind::Identifier => {
                let text = self.text().to_ascii_lowercase();
                match text.as_str() {
                    "inf" | "infinity" => f64::INFINITY,
                    "nan" => f64::NAN,
                    _ => return self.error(format!("Expected double, got: {text}")),
                }
            }
            _ => {
                let text = self.text();
                return self.error(format!("Expected double, got: {text}"));
            }
        };
        self.input.advance();
        Ok(if is_negative { -value } else { value })
    }

    // Values of reserved fields.

    fn skip_field(&mut self) -> Parsed<()> {
        if self.at("[") {
            self.consume_type_name()?;
        } else {
            self.before_whitespace(Self::consume_identifier)?;
        }
        self.try_consume_whitespace();
        if self.try_consume_colon() && !self.at("{") && !self.at("<") {
            self.skip_value()?;
        } else {
            self.skip_message()?;
        }
        self.consume_separator();
        Ok(())
    }

    fn skip_message(&mut self) -> Parsed<()> {
        let delimiter = self.consume_message_start()?;
        while !self.at_message_end() {
            self.skip_field()?;
        }
        self.consume(delimiter)
    }

    fn skip_value(&mut self) -> Parsed<()> {
        if self.at_kind(TokenKind::String) {
            while self.at_kind(TokenKind::String) {
                self.input.advance();
            }
            return Ok(());
        }
        if self.try_consume("[") {
            if self.try_consume("]") {
                return Ok(());
            }
            loop {
                if self.at("{") || self.at("<") {
                    self.skip_message()?;
                } else {
                    self.skip_value()?;
                }
                if self.try_consume("]") {
                    return Ok(());
                }
                self.consume(",")?;
            }
        }
        let is_negative = self.try_consume("-");
        let text = self.text().into_owned();
        match self.input.current().kind {
            TokenKind::Identifier if is_negative => {
                let lower = text.to_ascii_lowercase();
                if !matches!(lower.as_str(), "inf" | "infinity" | "nan") {
                    return self.error(format!("Invalid float number: {lower}"));
                }
            }
            TokenKind::Integer | TokenKind::Float | TokenKind::Identifier => {}
            _ => return self.error(format!("Cannot skip field value, unexpected token: {text}")),
        }
        self.input.advance();
        Ok(())
    }
}

/// The `type_url` and `value` fields when the message is an `Any`.
fn any_fields(pool: &DescriptorPool, message_type: MessageId) -> Option<(FieldId, FieldId)> {
    if pool[message_type].full_name != "google.protobuf.Any" {
        return None;
    }
    let type_url = pool.find_field_by_number(message_type, 1)?;
    let value = pool.find_field_by_number(message_type, 2)?;
    let is_string = |id: FieldId| pool[id].value_kind() == ValueKind::String;
    (is_string(type_url) && is_string(value)).then_some((type_url, value))
}
