//! Tokenizer for `.proto` files and for the protobuf text format.
//!
//! Follows the behavior of protoc's `io::Tokenizer`, including columns (tabs
//! advance to the next multiple of eight), error texts and how comments are
//! attached to declarations. Input is bytes: a file does not have to be valid
//! UTF-8 to be tokenized.

use std::borrow::Cow;

const TAB_WIDTH: i32 = 8;

/// Kind of a [`Token`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TokenKind {
    /// Before the first token was read.
    Start,
    /// End of the input.
    End,
    Identifier,
    /// Decimal, octal or hex integer, without a sign.
    Integer,
    Float,
    /// Quoted string with escapes still in place.
    String,
    /// Any other single character.
    Symbol,
    Whitespace,
    Newline,
    /// Run of characters allowed in a type URL.
    UrlChars,
}

/// A token as a range of the input. Lines and columns start at 0.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    start: usize,
    end: usize,
    pub line: i32,
    pub column: i32,
    pub end_column: i32,
}

/// An error or warning at a position. Line and column start at 0; line -1
/// means the position is not known.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub line: i32,
    pub column: i32,
    pub message: String,
    pub is_warning: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentStyle {
    /// `//` and `/* */`.
    Cpp,
    /// `#`.
    Shell,
}

/// Comments found between two tokens, see [`Tokenizer::next_with_comments`].
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct Comments {
    pub previous_trailing: String,
    pub detached: Vec<String>,
    pub next_leading: String,
}

enum CommentStart {
    Line,
    Block,
    /// A `/` that turned out to be a symbol; it is now the current token.
    Slash,
    None,
}

#[derive(Clone)]
pub struct Tokenizer<'a> {
    input: &'a [u8],
    pos: usize,
    line: i32,
    column: i32,
    current: Token,
    previous: Token,
    diagnostics: Vec<Diagnostic>,
    allow_f_after_float: bool,
    comment_style: CommentStyle,
    require_space_after_number: bool,
    allow_multiline_strings: bool,
    report_whitespace: bool,
    report_newlines: bool,
    report_url_chars: bool,
}

fn is_whitespace_no_newline(c: u8) -> bool {
    matches!(c, b' ' | b'\t' | b'\r' | 0x0b | 0x0c)
}

fn is_whitespace(c: u8) -> bool {
    c == b'\n' || is_whitespace_no_newline(c)
}

fn is_unprintable(c: u8) -> bool {
    (1..b' ').contains(&c)
}

fn is_octal_digit(c: u8) -> bool {
    (b'0'..=b'7').contains(&c)
}

fn is_letter(c: u8) -> bool {
    c.is_ascii_alphabetic() || c == b'_'
}

fn is_alphanumeric(c: u8) -> bool {
    c.is_ascii_alphanumeric() || c == b'_'
}

fn is_url_char(c: u8) -> bool {
    is_alphanumeric(c) || b"-.~!$&()*+,;=%/".contains(&c)
}

impl<'a> Tokenizer<'a> {
    pub fn new(input: &'a [u8]) -> Self {
        let start = Token {
            kind: TokenKind::Start,
            start: 0,
            end: 0,
            line: 0,
            column: 0,
            end_column: 0,
        };
        Self {
            input,
            pos: 0,
            line: 0,
            column: 0,
            current: start,
            previous: start,
            diagnostics: Vec::new(),
            allow_f_after_float: false,
            comment_style: CommentStyle::Cpp,
            require_space_after_number: true,
            allow_multiline_strings: false,
            report_whitespace: false,
            report_newlines: false,
            report_url_chars: false,
        }
    }

    pub fn current(&self) -> &Token {
        &self.current
    }

    pub fn previous(&self) -> &Token {
        &self.previous
    }

    /// Bytes of a token returned by this tokenizer.
    pub fn text(&self, token: &Token) -> &'a [u8] {
        &self.input[token.start..token.end]
    }

    pub fn current_text(&self) -> &'a [u8] {
        self.text(&self.current)
    }

    /// Current token for use in a message.
    pub fn current_text_lossy(&self) -> Cow<'a, str> {
        String::from_utf8_lossy(self.current_text())
    }

    /// Replaces the input. The new one must start with what was read of the
    /// old one before the next token is read.
    pub fn set_input(&mut self, input: &'a [u8]) {
        self.input = input;
    }

    pub fn input(&self) -> &'a [u8] {
        self.input
    }

    /// The part of the input after the current token.
    pub fn unread(&self) -> &'a [u8] {
        &self.input[self.pos..]
    }

    pub fn take_diagnostics(&mut self) -> Vec<Diagnostic> {
        std::mem::take(&mut self.diagnostics)
    }

    pub fn error(&mut self, line: i32, column: i32, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic {
            line,
            column,
            message: message.into(),
            is_warning: false,
        });
    }

    pub fn warning(&mut self, line: i32, column: i32, message: impl Into<String>) {
        self.diagnostics.push(Diagnostic {
            line,
            column,
            message: message.into(),
            is_warning: true,
        });
    }

    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(|d| !d.is_warning)
    }

    /// Accept `1.5f`, which the text format allows.
    pub fn set_allow_f_after_float(&mut self, value: bool) {
        self.allow_f_after_float = value;
    }

    pub fn set_comment_style(&mut self, style: CommentStyle) {
        self.comment_style = style;
    }

    pub fn set_require_space_after_number(&mut self, value: bool) {
        self.require_space_after_number = value;
    }

    pub fn set_allow_multiline_strings(&mut self, value: bool) {
        self.allow_multiline_strings = value;
    }

    pub fn report_whitespace(&self) -> bool {
        self.report_whitespace
    }

    /// Return whitespace as tokens. Turning it off also turns off newlines.
    pub fn set_report_whitespace(&mut self, report: bool) {
        self.report_whitespace = report;
        self.report_newlines &= report;
    }

    pub fn report_newlines(&self) -> bool {
        self.report_newlines
    }

    /// Return newlines as tokens. Turning it on also turns on whitespace.
    pub fn set_report_newlines(&mut self, report: bool) {
        self.report_newlines = report;
        self.report_whitespace |= report;
    }

    /// Return runs of URL characters as [`TokenKind::UrlChars`].
    pub fn set_report_url_chars(&mut self, report: bool) {
        self.report_url_chars = report;
    }

    fn at_end(&self) -> bool {
        self.pos >= self.input.len()
    }

    /// Character at the read position, 0 at the end of the input.
    fn peek(&self) -> u8 {
        self.input.get(self.pos).copied().unwrap_or(0)
    }

    fn next_char(&mut self) {
        match self.peek() {
            b'\n' => {
                self.line += 1;
                self.column = 0;
            }
            b'\t' => self.column += TAB_WIDTH - self.column % TAB_WIDTH,
            _ => self.column += 1,
        }
        self.pos += 1;
    }

    fn try_consume(&mut self, c: u8) -> bool {
        self.try_consume_one(|x| x == c)
    }

    fn try_consume_one(&mut self, class: impl Fn(u8) -> bool) -> bool {
        if !self.at_end() && class(self.peek()) {
            self.next_char();
            true
        } else {
            false
        }
    }

    fn consume_zero_or_more(&mut self, class: impl Fn(u8) -> bool) {
        while self.try_consume_one(&class) {}
    }

    fn consume_one_or_more(&mut self, class: impl Fn(u8) -> bool, error: &str) {
        if self.try_consume_one(&class) {
            self.consume_zero_or_more(class);
        } else {
            self.error_here(error);
        }
    }

    fn error_here(&mut self, message: &str) {
        self.error(self.line, self.column, message);
    }

    fn start_token(&mut self) {
        self.current = Token {
            kind: TokenKind::Start,
            start: self.pos,
            end: self.pos,
            line: self.line,
            column: self.column,
            end_column: self.column,
        };
    }

    fn end_token(&mut self) {
        self.current.end = self.pos;
        self.current.end_column = self.column;
    }

    fn consume_string(&mut self, delimiter: u8) {
        loop {
            match self.peek() {
                0 => {
                    self.error_here("Unexpected end of string.");
                    return;
                }
                b'\n' => {
                    if !self.allow_multiline_strings {
                        self.error_here("Multiline strings are not allowed. Did you miss a \"?.");
                        return;
                    }
                    self.next_char();
                }
                b'\\' => {
                    self.next_char();
                    self.consume_escape();
                }
                c => {
                    self.next_char();
                    if c == delimiter {
                        return;
                    }
                }
            }
        }
    }

    fn consume_escape(&mut self) {
        if self.try_consume_one(|c| b"abfnrtv\\?'\"".contains(&c))
            || self.try_consume_one(is_octal_digit)
        {
            return;
        }
        if self.try_consume(b'x') || self.try_consume(b'X') {
            if !self.try_consume_one(|c| c.is_ascii_hexdigit()) {
                self.error_here("Expected hex digits for escape sequence.");
            }
        } else if self.try_consume(b'u') {
            if !self.consume_hex_digits(4) {
                self.error_here("Expected four hex digits for \\u escape sequence.");
            }
        } else if self.try_consume(b'U') {
            let valid = self.try_consume(b'0')
                && self.try_consume(b'0')
                && (self.try_consume(b'0') || self.try_consume(b'1'))
                && self.consume_hex_digits(5);
            if !valid {
                self.error_here("Expected eight hex digits up to 10ffff for \\U escape sequence");
            }
        } else {
            self.error_here("Invalid escape sequence in string literal.");
        }
    }

    fn consume_hex_digits(&mut self, count: usize) -> bool {
        (0..count).all(|_| self.try_consume_one(|c| c.is_ascii_hexdigit()))
    }

    fn consume_number(&mut self, started_with_zero: bool, started_with_dot: bool) -> TokenKind {
        let mut is_float = false;
        if started_with_zero && (self.try_consume(b'x') || self.try_consume(b'X')) {
            self.consume_one_or_more(
                |c| c.is_ascii_hexdigit(),
                "\"0x\" must be followed by hex digits.",
            );
        } else if started_with_zero && self.peek().is_ascii_digit() {
            self.consume_zero_or_more(is_octal_digit);
            if self.peek().is_ascii_digit() {
                self.error_here("Numbers starting with leading zero must be in octal.");
                self.consume_zero_or_more(|c| c.is_ascii_digit());
            }
        } else {
            is_float = started_with_dot;
            self.consume_zero_or_more(|c| c.is_ascii_digit());
            if !started_with_dot && self.try_consume(b'.') {
                is_float = true;
                self.consume_zero_or_more(|c| c.is_ascii_digit());
            }
            if self.try_consume(b'e') || self.try_consume(b'E') {
                is_float = true;
                self.try_consume_one(|c| c == b'-' || c == b'+');
                self.consume_one_or_more(
                    |c| c.is_ascii_digit(),
                    "\"e\" must be followed by exponent.",
                );
            }
            if self.allow_f_after_float && (self.try_consume(b'f') || self.try_consume(b'F')) {
                is_float = true;
            }
        }
        if is_letter(self.peek()) && self.require_space_after_number {
            self.error_here("Need space between number and identifier.");
        } else if self.peek() == b'.' {
            self.error_here(if is_float {
                "Already saw decimal point or exponent; can't have another one."
            } else {
                "Hex and octal numbers must be integers."
            });
        }
        if is_float {
            TokenKind::Float
        } else {
            TokenKind::Integer
        }
    }

    fn consume_symbol(&mut self) {
        let c = self.peek();
        if c & 0x80 != 0 {
            self.error_here(&format!("Interpreting non ascii codepoint {c}."));
        }
        self.next_char();
    }

    fn consume_line_comment(&mut self, content: Option<&mut Vec<u8>>) {
        let start = self.pos;
        while self.peek() != 0 && self.peek() != b'\n' {
            self.next_char();
        }
        self.try_consume(b'\n');
        if let Some(content) = content {
            content.extend_from_slice(&self.input[start..self.pos]);
        }
    }

    fn consume_block_comment(&mut self, mut content: Option<&mut Vec<u8>>) {
        let start_line = self.line;
        let start_column = self.column - 2;
        let mut start = self.pos;
        let mut record = |bytes: &[u8]| {
            if let Some(content) = content.as_deref_mut() {
                content.extend_from_slice(bytes);
            }
        };
        loop {
            while !matches!(self.peek(), 0 | b'*' | b'/' | b'\n') {
                self.next_char();
            }
            if self.try_consume(b'\n') {
                record(&self.input[start..self.pos]);
                // Drop the leading whitespace and asterisk of the next line.
                self.consume_zero_or_more(is_whitespace_no_newline);
                if self.try_consume(b'*') && self.try_consume(b'/') {
                    return;
                }
                start = self.pos;
            } else if self.try_consume(b'*') {
                if self.try_consume(b'/') {
                    record(&self.input[start..self.pos - 2]);
                    return;
                }
            } else if self.try_consume(b'/') {
                if self.peek() == b'*' {
                    // The "*" is not consumed: a following "/" ends the comment.
                    self.error_here(
                        "\"/*\" inside block comment.  Block comments cannot be nested.",
                    );
                }
            } else {
                self.error_here("End-of-file inside block comment.");
                self.error(start_line, start_column, "  Comment started here.");
                record(&self.input[start..self.pos]);
                return;
            }
        }
    }

    fn try_consume_comment_start(&mut self) -> CommentStart {
        if self.comment_style == CommentStyle::Shell {
            return if self.try_consume(b'#') {
                CommentStart::Line
            } else {
                CommentStart::None
            };
        }
        if !self.try_consume(b'/') {
            CommentStart::None
        } else if self.try_consume(b'/') {
            CommentStart::Line
        } else if self.try_consume(b'*') {
            CommentStart::Block
        } else {
            self.current = Token {
                kind: TokenKind::Symbol,
                start: self.pos - 1,
                end: self.pos,
                line: self.line,
                column: self.column - 1,
                end_column: self.column,
            };
            CommentStart::Slash
        }
    }

    /// Skips whitespace; true when it has to be returned as a token.
    fn try_consume_whitespace(&mut self) -> bool {
        if self.report_newlines {
            if self.try_consume_one(is_whitespace_no_newline) {
                self.consume_zero_or_more(is_whitespace_no_newline);
                self.current.kind = TokenKind::Whitespace;
                return true;
            }
            return false;
        }
        if self.try_consume_one(is_whitespace) {
            self.consume_zero_or_more(is_whitespace);
            self.current.kind = TokenKind::Whitespace;
            return self.report_whitespace;
        }
        false
    }

    fn try_consume_newline(&mut self) -> bool {
        if self.report_whitespace && self.report_newlines && self.try_consume(b'\n') {
            self.current.kind = TokenKind::Newline;
            return true;
        }
        false
    }

    /// Moves to the next token. Returns false at the end of the input.
    pub fn advance(&mut self) -> bool {
        self.previous = self.current;
        while !self.at_end() {
            self.start_token();
            let report = self.try_consume_whitespace() || self.try_consume_newline();
            self.end_token();
            if report {
                return true;
            }
            match self.try_consume_comment_start() {
                CommentStart::Line => {
                    self.consume_line_comment(None);
                    continue;
                }
                CommentStart::Block => {
                    self.consume_block_comment(None);
                    continue;
                }
                CommentStart::Slash => return true,
                CommentStart::None => {}
            }
            if self.at_end() {
                break;
            }
            if is_unprintable(self.peek()) || self.peek() == 0 {
                self.error_here("Invalid control characters encountered in text.");
                self.next_char();
                self.consume_zero_or_more(|c| is_unprintable(c) || c == 0);
                continue;
            }
            self.start_token();
            self.current.kind = self.consume_token();
            self.end_token();
            return true;
        }
        self.start_token();
        self.current.kind = TokenKind::End;
        false
    }

    fn consume_token(&mut self) -> TokenKind {
        if self.report_url_chars {
            if self.try_consume_one(is_url_char) {
                self.consume_zero_or_more(is_url_char);
                return TokenKind::UrlChars;
            }
            self.consume_symbol();
            return TokenKind::Symbol;
        }
        if self.try_consume_one(is_letter) {
            self.consume_zero_or_more(is_alphanumeric);
            TokenKind::Identifier
        } else if self.try_consume(b'0') {
            self.consume_number(true, false)
        } else if self.try_consume(b'.') {
            if !self.try_consume_one(|c| c.is_ascii_digit()) {
                return TokenKind::Symbol;
            }
            if self.previous.kind == TokenKind::Identifier
                && self.current.line == self.previous.line
                && self.current.column == self.previous.end_column
            {
                // "foo.5": the user probably meant "foo.x5" or "foo .5".
                self.error(
                    self.line,
                    self.column - 2,
                    "Need space between identifier and decimal point.",
                );
            }
            self.consume_number(false, true)
        } else if self.try_consume_one(|c| c.is_ascii_digit()) {
            self.consume_number(false, false)
        } else if self.try_consume(b'"') {
            self.consume_string(b'"');
            TokenKind::String
        } else if self.try_consume(b'\'') {
            self.consume_string(b'\'');
            TokenKind::String
        } else {
            self.consume_symbol();
            TokenKind::Symbol
        }
    }

    /// Like [`advance`](Self::advance), and also returns the comments between
    /// the current and the next token, split by what they belong to.
    pub fn next_with_comments(&mut self) -> Comments {
        let mut collector = CommentCollector::default();
        self.advance_collecting(&mut collector);
        collector.finish()
    }

    fn advance_collecting(&mut self, collector: &mut CommentCollector) {
        let mut previous_line = self.line;
        let mut trailing_comment_end_line = -1;

        if self.current.kind == TokenKind::Start {
            // A UTF-8 byte order mark may start the file.
            if self.try_consume(0xef) && !(self.try_consume(0xbb) && self.try_consume(0xbf)) {
                self.error_here(
                    "Proto file starts with 0xEF but not UTF-8 BOM. \
                     Only UTF-8 is accepted for proto file.",
                );
                return;
            }
            collector.can_attach_to_previous = false;
            previous_line = -1;
        } else {
            // A comment on the same line belongs to the previous token.
            self.consume_zero_or_more(is_whitespace_no_newline);
            match self.try_consume_comment_start() {
                CommentStart::Line => {
                    trailing_comment_end_line = self.line;
                    self.consume_line_comment(Some(collector.line_comment_buffer()));
                    // A line comment on the next line is not part of this one.
                    collector.flush();
                }
                CommentStart::Block => {
                    self.consume_block_comment(Some(collector.block_comment_buffer()));
                    trailing_comment_end_line = self.line;
                    self.consume_zero_or_more(is_whitespace_no_newline);
                    collector.flush();
                }
                CommentStart::Slash => return,
                CommentStart::None => {
                    if !self.try_consume(b'\n') {
                        // The next token is on the same line: no comments.
                        self.advance();
                        return;
                    }
                }
            }
        }

        loop {
            self.consume_zero_or_more(is_whitespace_no_newline);
            match self.try_consume_comment_start() {
                CommentStart::Line => {
                    self.consume_line_comment(Some(collector.line_comment_buffer()));
                }
                CommentStart::Block => {
                    self.consume_block_comment(Some(collector.block_comment_buffer()));
                    // The rest of the line, so that it does not count as blank.
                    self.consume_zero_or_more(is_whitespace_no_newline);
                    self.try_consume(b'\n');
                }
                CommentStart::Slash => return,
                CommentStart::None => {
                    if self.try_consume(b'\n') {
                        // Blank line.
                        collector.flush();
                        collector.can_attach_to_previous = false;
                        continue;
                    }
                    let found = self.advance();
                    if !found || matches!(self.current_text(), b"}" | b"]" | b")") {
                        // Nothing follows in this scope to attach a comment to.
                        collector.flush();
                    }
                    if found
                        && (previous_line == self.line || trailing_comment_end_line == self.line)
                    {
                        collector.maybe_detach();
                    }
                    return;
                }
            }
        }
    }
}

/// Decides which declaration each comment belongs to.
struct CommentCollector {
    comments: Comments,
    buffer: Vec<u8>,
    flushed: usize,
    has_trailing: bool,
    has_comment: bool,
    is_line_comment: bool,
    can_attach_to_previous: bool,
}

impl Default for CommentCollector {
    fn default() -> Self {
        Self {
            comments: Comments::default(),
            buffer: Vec::new(),
            flushed: 0,
            has_trailing: false,
            has_comment: false,
            is_line_comment: false,
            can_attach_to_previous: true,
        }
    }
}

impl CommentCollector {
    /// Adjacent line comments form one comment.
    fn line_comment_buffer(&mut self) -> &mut Vec<u8> {
        if self.has_comment && !self.is_line_comment {
            self.flush();
        }
        self.has_comment = true;
        self.is_line_comment = true;
        &mut self.buffer
    }

    fn block_comment_buffer(&mut self) -> &mut Vec<u8> {
        if self.has_comment {
            self.flush();
        }
        self.has_comment = true;
        self.is_line_comment = false;
        &mut self.buffer
    }

    fn take_buffer(&mut self) -> String {
        self.has_comment = false;
        let text = String::from_utf8_lossy(&self.buffer).into_owned();
        self.buffer.clear();
        text
    }

    /// Finishes the buffered comment: it is not directly above the next token.
    fn flush(&mut self) {
        if !self.has_comment {
            return;
        }
        let text = self.take_buffer();
        if self.can_attach_to_previous {
            self.comments.previous_trailing.push_str(&text);
            self.has_trailing = true;
            self.can_attach_to_previous = false;
        } else {
            self.comments.detached.push(text);
        }
        self.flushed += 1;
    }

    /// The next token is on the same line as the previous one or as its only
    /// comment, so the comment could belong to either and is attached to none.
    fn maybe_detach(&mut self) {
        let count = self.flushed + usize::from(self.has_comment);
        if count == 1 {
            if self.has_trailing {
                let trailing = std::mem::take(&mut self.comments.previous_trailing);
                self.comments.detached.insert(0, trailing);
            }
            self.flush();
        }
    }

    fn finish(mut self) -> Comments {
        if self.has_comment {
            self.comments.next_leading = self.take_buffer();
        }
        self.comments
    }
}

/// True if the whole text is one identifier.
pub fn is_identifier(text: &[u8]) -> bool {
    text.first().is_some_and(|c| is_letter(*c)) && text.iter().all(|c| is_alphanumeric(*c))
}

/// Value of an integer token, or `None` if it is larger than `max`.
pub fn parse_integer(text: &[u8], max: u64) -> Option<u64> {
    let (digits, base) = match text {
        [b'0', b'x' | b'X', hex @ ..] => (hex, 16),
        [b'0', ..] => (text, 8),
        _ => (text, 10),
    };
    let mut value = 0u64;
    for digit in digits {
        let digit = (*digit as char).to_digit(base)?;
        value = value
            .checked_mul(u64::from(base))?
            .checked_add(u64::from(digit))?;
    }
    (value <= max).then_some(value)
}

/// Value of a float token, or of an integer token too large for `u64`.
/// Accepts the incomplete forms the tokenizer reports as errors, such as `1e`.
pub fn parse_float(text: &[u8]) -> f64 {
    try_parse_float(text).unwrap_or(0.0)
}

/// As [`parse_float`], or `None` for text that is no such token.
pub fn try_parse_float(text: &[u8]) -> Option<f64> {
    let text = std::str::from_utf8(text).ok()?;
    let text = text.strip_suffix(['f', 'F']).unwrap_or(text);
    let parsed = text.parse().ok().or_else(|| {
        let text = text.strip_suffix(['-', '+']).unwrap_or(text);
        text.strip_suffix(['e', 'E'])?.parse().ok()
    });
    parsed.filter(|_| !text.starts_with('-'))
}

/// Appends the value of a string token to `output`. The closing quote may be
/// missing if the tokenizer reported an unterminated string.
pub fn parse_string_append(token: &[u8], output: &mut Vec<u8>) {
    let Some((quote, body)) = token.split_first() else {
        return;
    };
    let mut rest = body;
    while let Some((&c, tail)) = rest.split_first() {
        if c == b'\\' && !tail.is_empty() {
            rest = parse_escape(tail, output);
        } else {
            if c != *quote || !tail.is_empty() {
                output.push(c);
            }
            rest = tail;
        }
    }
}

/// Value of a string token.
pub fn parse_string(token: &[u8]) -> Vec<u8> {
    let mut output = Vec::new();
    parse_string_append(token, &mut output);
    output
}

/// Reads one escape sequence after its backslash and returns what follows it.
fn parse_escape<'a>(text: &'a [u8], output: &mut Vec<u8>) -> &'a [u8] {
    match text[0] {
        b'0'..=b'7' => {
            let len = text
                .iter()
                .take(3)
                .take_while(|c| is_octal_digit(**c))
                .count();
            let value = text[..len]
                .iter()
                .fold(0u32, |value, c| value * 8 + u32::from(c - b'0'));
            output.push(value as u8);
            &text[len..]
        }
        b'x' | b'X' => {
            let digits = &text[1..];
            let len = digits
                .iter()
                .take(2)
                .take_while(|c| c.is_ascii_hexdigit())
                .count();
            output.push(hex_value(&digits[..len]).unwrap_or(0) as u8);
            &digits[len..]
        }
        b'u' | b'U' => parse_unicode_escape(text, output),
        c => {
            output.push(match c {
                b'a' => 0x07,
                b'b' => 0x08,
                b'f' => 0x0c,
                b'n' => b'\n',
                b'r' => b'\r',
                b't' => b'\t',
                b'v' => 0x0b,
                b'\\' | b'?' | b'\'' | b'"' => c,
                _ => b'?',
            });
            &text[1..]
        }
    }
}

fn hex_value(digits: &[u8]) -> Option<u32> {
    let mut value = 0;
    for digit in digits {
        value = value * 16 + (*digit as char).to_digit(16)?;
    }
    Some(value)
}

fn parse_unicode_escape<'a>(text: &'a [u8], output: &mut Vec<u8>) -> &'a [u8] {
    let len = if text[0] == b'u' { 4 } else { 8 };
    let Some(mut code_point) = text.get(1..1 + len).and_then(hex_value) else {
        output.push(text[0]);
        return &text[1..];
    };
    let mut rest = &text[1 + len..];
    // A UTF-16 surrogate pair written as two \u escapes.
    if (0xd800..0xdc00).contains(&code_point) {
        if let Some((trail, after)) = rest
            .strip_prefix(b"\\u")
            .and_then(|r| Some((hex_value(r.get(..4)?)?, &r[4..])))
        {
            if (0xdc00..0xe000).contains(&trail) {
                code_point = 0x10000 + (((code_point - 0xd800) << 10) | (trail - 0xdc00));
                rest = after;
            }
        }
    }
    append_utf8(code_point, output);
    rest
}

/// Encodes a code point. Unlike `char`, this also encodes lone surrogates.
fn append_utf8(code_point: u32, output: &mut Vec<u8>) {
    let continuation = |shift: u32| 0x80 | (code_point >> shift & 0x3f) as u8;
    match code_point {
        0..=0x7f => output.push(code_point as u8),
        0x80..=0x7ff => output.extend([0xc0 | (code_point >> 6) as u8, continuation(0)]),
        0x800..=0xffff => output.extend([
            0xe0 | (code_point >> 12) as u8,
            continuation(6),
            continuation(0),
        ]),
        0x10000..=0x10ffff => output.extend([
            0xf0 | (code_point >> 18) as u8,
            continuation(12),
            continuation(6),
            continuation(0),
        ]),
        _ => output.extend(format!("\\U{code_point:08x}").into_bytes()),
    }
}

#[cfg(test)]
mod tests;
