//! Reads the simple text files that some generator options name.

use std::fs::File;
use std::io::Read;

/// Text of an I/O error as C programs print it.
fn error_text(error: &std::io::Error) -> String {
    let text = error.to_string();
    match text.rfind(" (os error ") {
        Some(end) => text[..end].to_string(),
        None => text,
    }
}

fn is_space(c: char) -> bool {
    matches!(c, ' ' | '\t'..='\r')
}

/// Removes the characters that count as white space in C.
pub fn trim_spaces(text: &str) -> &str {
    text.trim_matches(is_space)
}

/// Removes white space, as [`trim_spaces`] does, at the end only.
pub fn trim_trailing_spaces(text: &str) -> &str {
    text.trim_end_matches(is_space)
}

/// Calls a function for every line of a file, without comments, which start
/// with `#`, and white space. Empty lines are left out.
pub fn read_lines(
    path: &str,
    mut consume: impl FnMut(&str) -> Result<(), String>,
) -> Result<(), String> {
    let mut file = File::open(path)
        .map_err(|error| format!("error: Unable to open \"{path}\", {}", error_text(&error)))?;
    let mut bytes = Vec::new();
    // What cannot be read, such as a directory, counts as the end of the file.
    let _ = file.read_to_end(&mut bytes);
    let text = String::from_utf8_lossy(&bytes);
    for (i, line) in text.split(['\n', '\r']).enumerate() {
        let line = line.split('#').next().unwrap_or_default();
        let line = trim_spaces(line);
        if !line.is_empty() {
            consume(line).map_err(|error| format!("error: {path} Line {}, {error}", i + 1))?;
        }
    }
    Ok(())
}
