//! Templates that are indented like the code around them.

use protoc_rs_generator::Printer;

/// Extends [`Printer`] with templates that may span several lines.
pub trait Template {
    /// Writes a template that only has variables from
    /// [`Printer::push_variables`].
    ///
    /// A template with several lines starts and ends on lines of its own:
    ///
    /// ```text
    /// p.write(r"
    ///     first line
    ///       second line
    /// ");
    /// ```
    ///
    /// Its lines have to be indented by four spaces more than the last one.
    /// Apart from that they are written as they are.
    fn write(&mut self, template: &str);

    /// Like [`Self::write`], with more variables.
    fn write_with(&mut self, variables: &[(&str, &str)], template: &str);
}

const EXTRA_INDENT: usize = 4;

impl Template for Printer {
    fn write(&mut self, template: &str) {
        self.write_with(&[], template);
    }

    fn write_with(&mut self, variables: &[(&str, &str)], template: &str) {
        match remove_indent(template) {
            Some(text) => self.print(variables, &text),
            None => self.print(variables, template),
        }
    }
}

/// The text of a template with indented lines, or `None` for other ones.
fn remove_indent(template: &str) -> Option<String> {
    let (lines, last) = template.strip_prefix('\n')?.rsplit_once('\n')?;
    let indent = last.len() + EXTRA_INDENT;
    let first = lines.split('\n').find(|line| !line.is_empty())?;
    if !first.starts_with(&" ".repeat(indent)) {
        return None;
    }
    let mut out = String::with_capacity(template.len());
    for line in lines.split('\n') {
        out.push_str(line.get(indent..).unwrap_or(""));
        out.push('\n');
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn templates_keep_empty_lines_and_inner_indentation() {
        // Arrange
        let mut printer = Printer::new();

        // Act
        printer.write("\n        a\n\n          b\n    ");

        // Assert
        assert_eq!(printer.into_string(), "a\n\n  b\n");
    }

    #[test]
    fn templates_without_indentation_are_written_as_they_are() {
        // Arrange
        let mut printer = Printer::new();

        // Act
        printer.write("\na\n  b\n");

        // Assert
        assert_eq!(printer.into_string(), "\na\n  b\n");
    }
}
