//! What the code generators have in common.
//!
//! The generators are ports of those in `protoc` and have to write the same
//! bytes. They get a [`Request`] and return a [`CodeGeneratorResponse`], like
//! a plugin.

mod base64;
mod features;
mod printer;

pub use crate::parser::number_format;
pub use base64::to_base64;
pub use features::LanguageFeatures;
pub use printer::{call, sub, Annotation, Printer, Sub};

use crate::analyzer::pool::{DescriptorPool, FileId};
use crate::schema::plugin::{CodeGeneratorResponse, GeneratedFile};
use crate::schema::SourceLocation;

/// The files to generate code for.
#[derive(Clone, Copy)]
pub struct Request<'a> {
    pub pool: &'a DescriptorPool,
    pub files: &'a [FileId],
    /// Text from the command line, such as `key=value,other`.
    pub parameter: &'a str,
}

/// Generates code for all files of the request.
pub type Generate = fn(&Request) -> Result<CodeGeneratorResponse, String>;

/// How a generator of this crate appears on the command line. `F` is the type
/// of the function.
#[derive(Debug, Clone, Copy)]
pub struct BuiltInGenerator<F> {
    /// Such as `--java_out`.
    pub flag: &'static str,
    /// Flag for parameters, such as `--java_opt`.
    pub option_flag: Option<&'static str>,
    pub help: &'static str,
    pub supports_editions: bool,
    pub generate: F,
}

/// The files a generator has written.
#[derive(Debug, Default)]
pub struct Output {
    files: Vec<GeneratedFile>,
}

impl Output {
    pub fn add(&mut self, name: impl Into<String>, content: impl Into<Vec<u8>>) {
        self.files.push(GeneratedFile {
            name: Some(name.into()),
            content: Some(content.into()),
            ..Default::default()
        });
    }

    /// Adds text at an insertion point of a file, which another generator may
    /// have written.
    pub fn insert(
        &mut self,
        name: impl Into<String>,
        insertion_point: impl Into<String>,
        content: impl Into<Vec<u8>>,
    ) {
        self.files.push(GeneratedFile {
            name: Some(name.into()),
            insertion_point: Some(insertion_point.into()),
            content: Some(content.into()),
            ..Default::default()
        });
    }

    pub fn into_response(self) -> CodeGeneratorResponse {
        CodeGeneratorResponse {
            file: self.files,
            ..Default::default()
        }
    }
}

/// Runs a generator that handles one file at a time.
pub fn generate_each(
    request: &Request,
    mut generate: impl FnMut(FileId, &mut Output) -> Result<(), String>,
) -> Result<CodeGeneratorResponse, String> {
    let mut output = Output::default();
    for file in request.files {
        let result = generate(*file, &mut output);
        result.map_err(|error| format!("{}: {error}", request.pool[*file].name))?;
    }
    Ok(output.into_response())
}

/// Splits a parameter such as `a=b,c` into keys and values.
pub fn parse_parameter(text: &str) -> Vec<(String, String)> {
    let parts = text.split(',').filter(|part| !part.is_empty());
    let pairs = parts.map(|part| part.split_once('=').unwrap_or((part, "")));
    pairs
        .map(|(key, value)| (key.to_string(), value.to_string()))
        .collect()
}

/// File name without `.proto` or `.protodevel`.
pub fn strip_proto(name: &str) -> &str {
    let stripped = name.strip_suffix(".protodevel");
    stripped
        .or_else(|| name.strip_suffix(".proto"))
        .unwrap_or(name)
}

/// Where an element is in its source file, with its comments.
pub fn source_location<'p>(
    pool: &'p DescriptorPool,
    file: FileId,
    path: &[i32],
) -> Option<&'p SourceLocation> {
    let info = pool[file].source_code_info.as_ref()?;
    info.location.iter().find(|location| location.path == path)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parameters_are_split_at_commas_and_the_first_equals_sign() {
        // Arrange
        let text = "a=b=c,,d,e=";

        // Act
        let pairs = parse_parameter(text);

        // Assert
        let expected = [("a", "b=c"), ("d", ""), ("e", "")];
        assert_eq!(pairs, expected.map(|(k, v)| (k.to_string(), v.to_string())));
    }
}
