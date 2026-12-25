//! Writing whole files, with the messages `protoc` prints when that fails.

use std::path::Path;

use crate::{error_text, Failed};

pub(crate) fn write_file(path: &str, contents: &[u8]) -> Result<(), Failed> {
    std::fs::write(Path::new(path), contents).map_err(|error| {
        eprintln!("{path}: {}", error_text(&error));
        Failed
    })
}
