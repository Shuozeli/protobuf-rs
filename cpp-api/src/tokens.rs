//! `io::Tokenizer` and `compiler::Parser`.

use protoc_rs::parser::tokenizer::{
    self, CommentStyle, Comments, Diagnostic, Token, TokenKind, Tokenizer,
};
use protoc_rs::parser::{parse_tokens, ErrorLocation, ParseOptions};
use protoc_rs::schema::DescriptorMessage;
use std::ffi::c_void;

use crate::calls::{count, Area};
use crate::ffi::{
    location_number, Bytes, ElementPosition, PositionReporter, Sink, SourceMessage, SourceReporter,
};

/// The options of `io::Tokenizer`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct TokenizerOptions {
    allow_f_after_float: bool,
    shell_comments: bool,
    require_space_after_number: bool,
    allow_multiline_strings: bool,
    report_whitespace: bool,
    report_newlines: bool,
    report_url_chars: bool,
}

/// `io::Tokenizer::Token`. The text belongs to the input.
#[repr(C)]
pub struct RawToken {
    kind: i32,
    text: Bytes,
    line: i32,
    column: i32,
    end_column: i32,
}

/// Where the comments before a token go.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CommentSinks {
    previous_trailing: Sink,
    /// Called once for each comment.
    detached: Sink,
    next_leading: Sink,
}

fn raw_token(tokenizer: &Tokenizer, token: &Token) -> RawToken {
    RawToken {
        kind: match token.kind {
            TokenKind::Start => 0,
            TokenKind::End => 1,
            TokenKind::Identifier => 2,
            TokenKind::Integer => 3,
            TokenKind::Float => 4,
            TokenKind::String => 5,
            TokenKind::Symbol => 6,
            TokenKind::Whitespace => 7,
            TokenKind::Newline => 8,
            TokenKind::UrlChars => 9,
        },
        text: tokenizer.text(token).into(),
        line: token.line,
        column: token.column,
        end_column: token.end_column,
    }
}

/// The input of a tokenizer, which the caller reads piece by piece.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Input {
    context: *mut c_void,
    /// Reads another piece, or returns false at the end. Always gives the
    /// whole input so far.
    read_more: unsafe extern "C" fn(*mut c_void, *mut Bytes) -> bool,
}

pub struct TokenStream {
    tokenizer: Tokenizer<'static>,
    input: Input,
}

impl TokenStream {
    /// Returns false when there is no more input.
    fn read_more(&mut self) -> bool {
        let mut all = Bytes::from("");
        // The old bytes may move.
        self.tokenizer.set_input(b"");
        // SAFETY: the input is valid until the stream is freed, and the caller
        // keeps the bytes until it reads more or frees the stream.
        unsafe {
            let has_more = (self.input.read_more)(self.input.context, &raw mut all);
            self.tokenizer.set_input(all.get());
            has_more
        }
    }

    /// Repeats a step with more input as long as it uses all of it.
    fn step<T>(&mut self, options: TokenizerOptions, run: impl Fn(&mut Tokenizer) -> T) -> T {
        apply_options(&mut self.tokenizer, options);
        loop {
            let mut start = self.tokenizer.clone();
            start.set_input(b"");
            let result = run(&mut self.tokenizer);
            if !self.tokenizer.unread().is_empty() {
                return result;
            }
            if !self.read_more() {
                return result;
            }
            start.set_input(self.tokenizer.input());
            self.tokenizer = start;
        }
    }
}

fn apply_options(tokenizer: &mut Tokenizer, options: TokenizerOptions) {
    tokenizer.set_allow_f_after_float(options.allow_f_after_float);
    tokenizer.set_comment_style(match options.shell_comments {
        true => CommentStyle::Shell,
        false => CommentStyle::Cpp,
    });
    tokenizer.set_require_space_after_number(options.require_space_after_number);
    tokenizer.set_allow_multiline_strings(options.allow_multiline_strings);
    tokenizer.set_report_whitespace(options.report_whitespace);
    tokenizer.set_report_newlines(options.report_newlines);
    tokenizer.set_report_url_chars(options.report_url_chars);
}

/// # Safety
///
/// The reporter must be valid.
unsafe fn report(diagnostics: &[Diagnostic], reporter: SourceReporter) {
    for diagnostic in diagnostics {
        let message = SourceMessage {
            file: "".into(),
            text: diagnostic.message.as_str().into(),
            line: diagnostic.line,
            column: diagnostic.column,
            is_warning: diagnostic.is_warning,
        };
        // SAFETY: as promised by the caller.
        unsafe { reporter.report(&message) };
    }
}

/// # Safety
///
/// See the crate. `input` is valid until the tokenizer is freed.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_tokenizer_new(input: Input) -> *mut TokenStream {
    count(Area::Tokenizer);
    let mut stream = TokenStream {
        tokenizer: Tokenizer::new(b""),
        input,
    };
    stream.read_more();
    Box::into_raw(Box::new(stream))
}

/// # Safety
///
/// See the crate. `tokenizer` is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_tokenizer_free(tokenizer: *mut TokenStream) {
    // SAFETY: it is from `protoc_rs_tokenizer_new`.
    drop(unsafe { Box::from_raw(tokenizer) });
}

/// Goes to the next token. `comments` may be null.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_tokenizer_next(
    tokenizer: &mut TokenStream,
    options: TokenizerOptions,
    comments: *const CommentSinks,
    reporter: SourceReporter,
) -> bool {
    count(Area::Tokenizer);
    // SAFETY: null or valid.
    match unsafe { comments.as_ref() } {
        None => {
            tokenizer.step(options, |tokens| tokens.advance());
        }
        Some(sinks) => {
            let Comments {
                previous_trailing,
                detached,
                next_leading,
            } = tokenizer.step(options, |tokens| tokens.next_with_comments());
            // SAFETY: the sinks are valid.
            unsafe {
                sinks.previous_trailing.set(previous_trailing.as_bytes());
                for comment in detached {
                    sinks.detached.set(comment.as_bytes());
                }
                sinks.next_leading.set(next_leading.as_bytes());
            }
        }
    }
    let tokenizer = &mut tokenizer.tokenizer;
    // SAFETY: the reporter is valid.
    unsafe { report(&tokenizer.take_diagnostics(), reporter) };
    tokenizer.current().kind != TokenKind::End
}

#[no_mangle]
pub extern "C" fn protoc_rs_tokenizer_current(tokenizer: &TokenStream) -> RawToken {
    raw_token(&tokenizer.tokenizer, tokenizer.tokenizer.current())
}

/// Number of bytes that are not read yet.
#[no_mangle]
pub extern "C" fn protoc_rs_tokenizer_unread(tokenizer: &TokenStream) -> usize {
    tokenizer.tokenizer.unread().len()
}

/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_is_identifier(text: Bytes) -> bool {
    count(Area::Tokenizer);
    // SAFETY: valid during the call.
    tokenizer::is_identifier(unsafe { text.get() })
}

/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_parse_integer(text: Bytes, max: u64, output: &mut u64) -> bool {
    count(Area::Tokenizer);
    // SAFETY: valid during the call.
    let value = tokenizer::parse_integer(unsafe { text.get() }, max);
    if let Some(value) = value {
        *output = value;
    }
    value.is_some()
}

/// Returns false if the text is not a number as a whole.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_parse_float(text: Bytes, output: &mut f64) -> bool {
    count(Area::Tokenizer);
    // SAFETY: valid during the call.
    let value = tokenizer::try_parse_float(unsafe { text.get() });
    if let Some(value) = value {
        *output = value;
    }
    value.is_some()
}

/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_parse_string(text: Bytes, output: Sink) {
    count(Area::Tokenizer);
    // SAFETY: valid during the call.
    unsafe { output.set(&tokenizer::parse_string(text.get())) };
}

/// The options of `compiler::Parser`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct ParserOptions {
    require_syntax: bool,
    stop_after_syntax: bool,
}

/// Reads the rest of the input as a file. Returns false when there are errors
/// other than in single tokens.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_parse(
    tokenizer: &mut TokenStream,
    tokenizer_options: TokenizerOptions,
    options: ParserOptions,
    file: Sink,
    syntax: Sink,
    positions: PositionReporter,
    reporter: SourceReporter,
) -> bool {
    count(Area::Parser);
    let options = ParseOptions {
        require_syntax: options.require_syntax,
        stop_after_syntax: options.stop_after_syntax,
    };
    if !options.stop_after_syntax {
        while tokenizer.read_more() {}
    }
    let parsed = tokenizer.step(tokenizer_options, |tokens| parse_tokens(tokens, options));
    // SAFETY: sinks and reporters are valid.
    unsafe {
        report(&parsed.diagnostics, reporter);
        file.set(&parsed.file.to_bytes());
        syntax.set(parsed.syntax.as_bytes());
        for (path, location, (line, column)) in parsed.locations.elements() {
            positions.report(&ElementPosition {
                path: path.as_ptr(),
                path_size: path.len(),
                location: location_number(location),
                import: "".into(),
                line,
                column,
            });
        }
        for (name, (line, column)) in parsed.locations.imports() {
            positions.report(&ElementPosition {
                path: std::ptr::null(),
                path_size: 0,
                location: location_number(ErrorLocation::Import),
                import: name.into(),
                line,
                column,
            });
        }
    }
    !parsed.has_syntax_errors()
}
