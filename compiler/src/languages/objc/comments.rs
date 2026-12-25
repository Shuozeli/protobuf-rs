//! Copies comments from the `.proto` file.

use crate::analyzer::pool::File;
use crate::generator::{call, sub, Printer};
use crate::languages::objc::line_file::trim_trailing_spaces;
use crate::schema::SourceLocation;
use std::collections::HashMap;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum CommentStyle {
    Normal,
    /// With an empty line before it.
    Separated,
    /// On several lines, even if it is short.
    Multiline,
}

/// The comments of a file by the path of the element they belong to.
pub struct Comments<'a> {
    locations: HashMap<&'a [i32], &'a SourceLocation>,
}

impl<'a> Comments<'a> {
    pub fn new(file: &'a File, is_enabled: bool) -> Self {
        let info = file.source_code_info.as_ref().filter(|_| is_enabled);
        let locations = info.into_iter().flat_map(|info| &info.location);
        Self {
            locations: locations
                .map(|location| (location.path.as_slice(), location))
                .collect(),
        }
    }

    pub fn write(&self, p: &mut Printer, path: &[i32], style: CommentStyle) {
        let Some(location) = self.locations.get(path) else {
            return;
        };
        let leading = location.leading_comments.as_deref().unwrap_or_default();
        let comments = match leading {
            "" => location.trailing_comments.as_deref().unwrap_or_default(),
            _ => leading,
        };
        let comments = comments.trim_end_matches('\n');
        if comments.is_empty() {
            return;
        }
        let lines: Vec<String> = comments.split('\n').map(comment_line).collect();
        if style == CommentStyle::Separated {
            p.emit(vec![], "\n");
        }
        if let ([line], true) = (lines.as_slice(), style != CommentStyle::Multiline) {
            p.emit(vec![sub("text", line)], "/** $text$ */\n");
            return;
        }
        p.emit(
            vec![call("lines", |p| {
                for line in &lines {
                    p.emit(vec![sub("text", line)], "*$ text$\n");
                }
            })],
            r#"
              /**
               $lines$
               **/
            "#,
        );
    }
}

/// Removes one space at the start and all at the end, and escapes what means
/// something in documentation or ends the comment.
fn comment_line(line: &str) -> String {
    let line = trim_trailing_spaces(line.strip_prefix(' ').unwrap_or(line));
    let mut result = String::with_capacity(line.len());
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\\' | '@' => result.extend(['\\', c]),
            '/' if chars.next_if_eq(&'*').is_some() => result.push_str("/\\*"),
            '*' if chars.next_if_eq(&'/').is_some() => result.push_str("*\\/"),
            _ => result.push(c),
        }
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn markers_in_comments_are_escaped() {
        // Arrange
        let line = "  @a \\ /*/ **/ x\t ";

        // Act
        let line = comment_line(line);

        // Assert
        assert_eq!(line, " \\@a \\\\ /\\*/ **\\/ x");
    }
}
