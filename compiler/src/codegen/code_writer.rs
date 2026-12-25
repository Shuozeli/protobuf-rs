//! Indentation-aware string builder for generating source code.

/// Indentation-aware string builder.
pub struct CodeWriter {
    buf: String,
    indent: usize,
}

impl CodeWriter {
    /// Create a new CodeWriter.
    pub fn new() -> Self {
        Self {
            buf: String::with_capacity(8192),
            indent: 0,
        }
    }

    /// Write an indented line (with trailing newline).
    pub fn line(&mut self, s: &str) {
        for _ in 0..self.indent {
            self.buf.push_str("  ");
        }
        self.buf.push_str(s);
        self.buf.push('\n');
    }

    /// Write a blank line.
    pub fn blank(&mut self) {
        self.buf.push('\n');
    }

    /// Increase indentation by one level.
    pub fn indent(&mut self) {
        self.indent += 1;
    }

    /// Decrease indentation by one level.
    pub fn dedent(&mut self) {
        debug_assert!(self.indent > 0, "dedent below zero");
        self.indent -= 1;
    }

    /// Consume the writer and return the generated source code.
    /// Trailing blank lines are trimmed so the output ends with exactly one newline.
    pub fn finish(self) -> String {
        let trimmed = self.buf.trim_end_matches('\n');
        format!("{trimmed}\n")
    }
}

impl Default for CodeWriter {
    fn default() -> Self {
        Self::new()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn lines_are_indented() {
        // Arrange
        let mut w = CodeWriter::new();

        // Act
        w.line("a:");
        w.indent();
        w.line("b");
        w.dedent();
        w.blank();
        w.line("c");
        w.blank();

        // Assert
        assert_eq!(w.finish(), "a:\n  b\n\nc\n");
    }
}
