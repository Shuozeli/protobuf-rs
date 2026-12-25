//! Tokenizer and parser for `.proto` files.

mod file_parser;
mod location;
pub mod number_format;
pub mod tokenizer;

pub use file_parser::{parse_file, parse_tokens, ParseOptions, ParsedFile};
pub use location::{ErrorLocation, SourceLocationTable};
pub use tokenizer::Diagnostic;

use crate::schema::{FileDescriptorProto, Position, Span};

/// First error found in a file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ParseError {
    pub message: String,
    pub span: Span,
}

impl std::fmt::Display for ParseError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "{}:{}: {}",
            self.span.start.line, self.span.start.column, self.message
        )
    }
}

impl std::error::Error for ParseError {}

/// Parses a file and stops at the first error. See [`parse_file`] for all
/// errors, warnings and the positions of elements.
pub fn parse(source: &str) -> Result<FileDescriptorProto, ParseError> {
    let parsed = parse_file(source.as_bytes());
    match parsed.diagnostics.into_iter().find(|d| !d.is_warning) {
        Some(error) => Err(ParseError {
            span: Span::point(position(source, error.line, error.column)),
            message: error.message,
        }),
        None => Ok(parsed.file),
    }
}

fn position(source: &str, line: i32, column: i32) -> Position {
    let line = usize::try_from(line).unwrap_or(0);
    let column = usize::try_from(column).unwrap_or(0);
    let line_start = source
        .split_inclusive('\n')
        .take(line)
        .map(str::len)
        .sum::<usize>();
    let offset = (line_start + column).min(source.len());
    Position::new(line + 1, column + 1, offset)
}
