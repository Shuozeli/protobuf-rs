//! The protobuf text format, for `--encode`, `--decode` and options with
//! message values.

mod parse;
mod print;

pub use parse::{parse, parse_partial, TextError, TypeFinder};
pub use print::{print, print_unknown_fields};

#[cfg(test)]
mod tests;
