//! Writes generated code from templates.

use protoc_rs_schema::{AnnotationSemantic, GeneratedCodeAnnotation, GeneratedCodeInfo};
use std::collections::HashMap;
use std::ops::Range;

const DEFAULT_DELIMITER: char = '$';
/// Starts a comment in a template that is not written.
const IGNORED_COMMENT: &str = "//~";

/// The element of a `.proto` file that a piece of generated code is for.
#[derive(Debug, Clone)]
pub struct Annotation {
    pub source_file: String,
    /// Path of the element in `FileDescriptorProto`.
    pub path: Vec<i32>,
    pub semantic: Option<AnnotationSemantic>,
}

/// What a variable stands for.
enum Value<'a> {
    Text(String),
    /// Writes to the printer.
    Call(Box<dyn FnMut(&mut Printer) + 'a>),
}

/// A variable of a template.
pub struct Sub<'a> {
    key: String,
    value: Value<'a>,
    /// One of these characters is left out if it comes after the variable.
    consume_after: &'static str,
    consume_parens_if_empty: bool,
    annotation: Option<Annotation>,
}

/// A variable that stands for a text.
pub fn sub<'a>(key: impl Into<String>, value: impl ToString) -> Sub<'a> {
    Sub {
        key: key.into(),
        value: Value::Text(value.to_string()),
        consume_after: "",
        consume_parens_if_empty: false,
        annotation: None,
    }
}

/// A variable that stands for what a function writes. A `;` or `,` after it
/// is left out, so templates can look like code.
pub fn call<'a>(key: impl Into<String>, function: impl FnMut(&mut Printer) + 'a) -> Sub<'a> {
    Sub {
        key: key.into(),
        value: Value::Call(Box::new(function)),
        consume_after: ";,",
        consume_parens_if_empty: false,
        annotation: None,
    }
}

impl Sub<'_> {
    /// Leaves out one of the characters if it comes after the variable.
    pub fn with_suffix(mut self, characters: &'static str) -> Self {
        self.consume_after = characters;
        self
    }

    /// Leaves out the parentheses after the variable if it is empty.
    pub fn conditional_function_call(mut self) -> Self {
        self.consume_parens_if_empty = true;
        self
    }

    /// Records where the variable is in the generated code.
    pub fn annotated_as(mut self, annotation: Option<Annotation>) -> Self {
        self.annotation = annotation;
        self
    }
}

#[derive(Clone)]
struct TextVariable {
    text: String,
    consume_after: &'static str,
    consume_parens_if_empty: bool,
}

struct Chunk<'t> {
    text: &'t str,
    is_variable: bool,
}

struct Line<'t> {
    chunks: Vec<Chunk<'t>>,
    indent: usize,
}

struct Template<'t> {
    lines: Vec<Line<'t>>,
    /// Starts with a line break and is indented like the code around it.
    is_raw: bool,
}

/// Writes text with variables such as `$name$` and keeps track of the
/// indentation. A port of `google::protobuf::io::Printer`.
///
/// Templates with mistakes, such as unknown variables, make it panic.
#[derive(Default)]
pub struct Printer {
    out: String,
    indent: usize,
    spaces_per_indent: usize,
    /// Stands around variables.
    delimiter: char,
    is_inside_line: bool,
    frames: Vec<HashMap<String, TextVariable>>,
    paren_depth: usize,
    parens_to_omit: Vec<usize>,
    /// By name, what the text of variables is recorded as.
    annotation_frames: Vec<HashMap<String, Annotation>>,
    annotations: GeneratedCodeInfo,
}

/// The annotations of variables, by name.
fn take_annotations(variables: &mut [Sub]) -> HashMap<String, Annotation> {
    let take = |variable: &mut Sub| Some((variable.key.clone(), variable.annotation.take()?));
    variables.iter_mut().filter_map(take).collect()
}

impl Printer {
    pub fn new() -> Self {
        Self::with_spaces_per_indent(2)
    }

    pub fn with_spaces_per_indent(spaces: usize) -> Self {
        Self {
            spaces_per_indent: spaces,
            delimiter: DEFAULT_DELIMITER,
            ..Default::default()
        }
    }

    /// Uses another character than `$` around variables.
    pub fn with_delimiter(mut self, delimiter: char) -> Self {
        self.delimiter = delimiter;
        self
    }

    pub fn into_string(self) -> String {
        self.out
    }

    /// The text and the places of the annotated variables in it.
    pub fn into_annotated(self) -> (String, GeneratedCodeInfo) {
        (self.out, self.annotations)
    }

    pub fn indent(&mut self) {
        self.indent += self.spaces_per_indent;
    }

    pub fn outdent(&mut self) {
        assert!(
            self.indent >= self.spaces_per_indent,
            "outdent without matching indent"
        );
        self.indent -= self.spaces_per_indent;
    }

    /// Runs a function with more indentation.
    pub fn with_indent(&mut self, write: impl FnOnce(&mut Self)) {
        self.indent();
        write(self);
        self.outdent();
    }

    /// Adds variables until [`Self::pop_variables`]. They hide earlier ones
    /// with the same name.
    pub fn push_variables(&mut self, mut variables: Vec<Sub<'_>>) {
        self.annotation_frames
            .push(take_annotations(&mut variables));
        let mut frame = HashMap::new();
        for variable in variables {
            let Value::Text(text) = variable.value else {
                panic!("functions are only allowed in emit: {}", variable.key);
            };
            let value = TextVariable {
                text,
                consume_after: variable.consume_after,
                consume_parens_if_empty: variable.consume_parens_if_empty,
            };
            let previous = frame.insert(variable.key, value);
            assert!(previous.is_none(), "repeated variable");
        }
        self.frames.push(frame);
    }

    pub fn pop_variables(&mut self) {
        self.frames.pop();
        self.annotation_frames.pop();
    }

    /// Runs a function in which variables with these names are annotated,
    /// wherever their text comes from.
    pub fn with_annotations(
        &mut self,
        annotations: Vec<(&str, Option<Annotation>)>,
        write: impl FnOnce(&mut Self),
    ) {
        let annotations = annotations.into_iter();
        let present = annotations.filter_map(|(name, it)| Some((name.to_string(), it?)));
        self.annotation_frames.push(present.collect());
        write(self);
        self.annotation_frames.pop();
    }

    /// Records which text is from the variable.
    fn annotate(&mut self, name: &str, range: Range<usize>) {
        let mut frames = self.annotation_frames.iter().rev();
        let Some(annotation) = frames.find_map(|frame| frame.get(name)).cloned() else {
            return;
        };
        self.annotations.annotation.push(GeneratedCodeAnnotation {
            path: annotation.path,
            source_file: Some(annotation.source_file),
            begin: Some(range.start as i32),
            end: Some(range.end as i32),
            semantic: annotation.semantic,
            ..Default::default()
        });
    }

    /// Runs a function with more variables.
    pub fn with_variables(&mut self, variables: Vec<Sub<'_>>, write: impl FnOnce(&mut Self)) {
        self.push_variables(variables);
        write(self);
        self.pop_variables();
    }

    /// The text of a variable from [`Self::push_variables`].
    pub fn variable(&self, name: &str) -> &str {
        let text = self
            .find_variable(name)
            .map(|variable| variable.text.as_str());
        text.unwrap_or_else(|| panic!("undefined variable: {name:?}"))
    }

    fn find_variable(&self, name: &str) -> Option<&TextVariable> {
        self.frames.iter().rev().find_map(|frame| frame.get(name))
    }

    /// Writes a template. If it starts with a line break, that line break and
    /// the indentation of the first line are left out of every line, and
    /// lines that only consist of an empty variable are left out.
    ///
    /// Functions in `variables` can only be used in this template, texts also
    /// in the templates that these functions write.
    pub fn emit(&mut self, mut variables: Vec<Sub<'_>>, template: &str) {
        let mut frame = HashMap::new();
        for variable in &variables {
            if let Value::Text(text) = &variable.value {
                let value = TextVariable {
                    text: text.clone(),
                    consume_after: variable.consume_after,
                    consume_parens_if_empty: variable.consume_parens_if_empty,
                };
                let previous = frame.insert(variable.key.clone(), value);
                assert!(previous.is_none(), "repeated variable: {}", variable.key);
            }
        }
        self.frames.push(frame);
        self.annotation_frames
            .push(take_annotations(&mut variables));
        let template = self.tokenize(template, true);
        self.write_template(&template, &mut variables, &[]);
        self.pop_variables();
    }

    /// Writes a template as it is, except for the variables.
    pub fn print(&mut self, variables: &[(&str, &str)], template: &str) {
        let variables = variables.iter().map(|(key, value)| sub(*key, *value));
        self.push_variables(variables.collect());
        let template = self.tokenize(template, false);
        self.write_template(&template, &mut Vec::new(), &[]);
        self.pop_variables();
    }

    /// Like [`Self::print`], with arguments for `$1$` to `$9$`. All of them
    /// must be used, and in that order at first.
    pub fn format(&mut self, template: &str, arguments: &[&str]) {
        let template = self.tokenize(template, false);
        self.write_template(&template, &mut Vec::new(), arguments);
    }

    /// Writes text without variables. Only its first line is indented.
    pub fn print_raw(&mut self, text: &str) {
        if text.is_empty() {
            return;
        }
        if !text.starts_with('\n') {
            self.start_line();
        }
        if self.parens_to_omit.is_empty() {
            self.out.push_str(text);
            return;
        }
        for c in text.chars() {
            match c {
                '(' => {
                    self.paren_depth += 1;
                    if self.parens_to_omit.last() == Some(&self.paren_depth) {
                        continue;
                    }
                }
                ')' => {
                    let is_omitted = self.parens_to_omit.last() == Some(&self.paren_depth);
                    self.paren_depth = self.paren_depth.wrapping_sub(1);
                    if is_omitted {
                        self.parens_to_omit.pop();
                        continue;
                    }
                }
                _ => {}
            }
            self.out.push(c);
        }
    }

    fn start_line(&mut self) {
        if !self.is_inside_line {
            self.out.extend(std::iter::repeat_n(' ', self.indent));
            self.is_inside_line = true;
        }
    }

    fn tokenize<'t>(&self, template: &'t str, strips_indent: bool) -> Template<'t> {
        let mut text = template;
        let mut raw_indent = 0;
        let mut is_raw = false;
        if strips_indent {
            (text, raw_indent, is_raw) = self.strip_raw_start(template);
        }
        let mut lines = Vec::new();
        for (i, line) in text.split('\n').enumerate() {
            let mut line = line;
            if is_raw {
                if let Some(comment) = line.find(IGNORED_COMMENT) {
                    line = &line[..comment];
                    if line.trim_start().is_empty() {
                        continue;
                    }
                }
            }
            let mut indent = 0;
            if i > 0 {
                let rest = line.trim_start_matches(' ');
                indent = line.len() - rest.len();
                line = rest;
            }
            lines.push(Line {
                chunks: split_line(line, self.delimiter),
                indent: indent.saturating_sub(raw_indent),
            });
        }
        if is_raw {
            while lines.last().is_some_and(|line| line.chunks.is_empty()) {
                lines.pop();
            }
        }
        Template { lines, is_raw }
    }

    /// Removes the line breaks and indentation at the start of a template.
    fn strip_raw_start<'t>(&self, template: &'t str) -> (&'t str, usize, bool) {
        let mut text = template;
        let mut indent = 0;
        let mut is_raw = false;
        // Directives of the C preprocessor are never indented.
        let mut first_directive = None;
        while let Some(rest) = text.strip_prefix('\n') {
            text = rest;
            if text.starts_with('#') {
                first_directive.get_or_insert(text);
                if let Some(end) = text.find('\n') {
                    text = &text[end..];
                    continue;
                }
            }
            is_raw = true;
            let rest = text.trim_start_matches(' ');
            indent = text.len() - rest.len();
            text = rest;
        }
        text = first_directive.unwrap_or(text);
        if text.is_empty() {
            return (template, 0, false);
        }
        if self.is_inside_line && text.starts_with('#') {
            text = template;
        }
        (text, indent, is_raw)
    }

    fn write_template(
        &mut self,
        template: &Template,
        variables: &mut Vec<Sub<'_>>,
        arguments: &[&str],
    ) {
        let original_indent = self.indent;
        let mut used_arguments = 0;
        let mut skips_newline = false;
        let mut previous_was_empty = true;
        for (i, line) in template.lines.iter().enumerate() {
            let is_blank = template.is_raw && !self.is_inside_line && !previous_was_empty;
            if i > 0 && !skips_newline && !is_blank {
                self.out.push('\n');
                self.is_inside_line = false;
            }
            previous_was_empty = line.chunks.is_empty();
            // The end of an annotation on a line of its own adds no line.
            skips_newline = matches!(line.chunks.as_slice(), [only]
                if only.is_variable && only.text.starts_with("_end$"));
            self.indent = original_indent + line.indent;
            self.write_line(line, variables, arguments, &mut used_arguments);
        }
        self.indent = original_indent;
        assert!(
            used_arguments == arguments.len(),
            "unused arguments: {arguments:?}"
        );
        if template.is_raw && self.is_inside_line {
            self.out.push('\n');
            self.is_inside_line = false;
        }
    }

    fn write_line(
        &mut self,
        line: &Line,
        variables: &mut Vec<Sub<'_>>,
        arguments: &[&str],
        used_arguments: &mut usize,
    ) {
        let mut chunks = line.chunks.iter().peekable();
        while let Some(chunk) = chunks.next() {
            if !chunk.is_variable {
                self.print_raw(chunk.text);
                continue;
            }
            let without_prefix = chunk.text.trim_start();
            let name = without_prefix.trim_end();
            let prefix = &chunk.text[..chunk.text.len() - without_prefix.len()];
            let suffix = &without_prefix[name.len()..];
            if chunk.text.is_empty() {
                self.print_raw(self.delimiter.encode_utf8(&mut [0; 4]));
                continue;
            }
            assert!(!name.is_empty(), "unexpected empty variable");
            if name.starts_with("_end$") || name.starts_with('}') {
                continue;
            }
            if name.starts_with("_start$") {
                self.start_line();
                if let Some(next) = chunks.next() {
                    self.print_raw(next.text.trim_start_matches(' '));
                }
                continue;
            }
            if let Some(digit) = name.strip_prefix('{') {
                self.start_line();
                argument(digit, arguments, used_arguments);
                continue;
            }

            let start = self.out.len();
            let mut consume_after = "";
            let mut consume_parens = false;
            let is_argument = name.starts_with(|c: char| c.is_ascii_digit());
            let function = variables
                .iter_mut()
                .find(|variable| variable.key == name && matches!(variable.value, Value::Call(_)));
            let range = if is_argument {
                let text = argument(name, arguments, used_arguments);
                self.write_variable(prefix, text, suffix)
            } else if let Some(variable) = function {
                assert!(
                    prefix.is_empty() && suffix.is_empty(),
                    "functions cannot have spaces around their name: {name}"
                );
                consume_after = variable.consume_after;
                consume_parens = variable.consume_parens_if_empty;
                if let Value::Call(function) = &mut variable.value {
                    function(self);
                }
                start..self.out.len()
            } else {
                let variable = self.find_variable(name).cloned();
                let variable = variable.unwrap_or_else(|| panic!("undefined variable: {name:?}"));
                consume_after = variable.consume_after;
                consume_parens = variable.consume_parens_if_empty;
                self.write_variable(prefix, &variable.text, suffix)
            };

            if consume_parens && self.out.len() == start {
                self.parens_to_omit.push(self.paren_depth + 1);
            }
            if !consume_after.is_empty() {
                if let Some(next) = chunks.next_if(|next| !next.is_variable) {
                    let mut text = next.text;
                    if text.starts_with(|c: char| consume_after.contains(c)) {
                        text = &text[1..];
                    }
                    self.print_raw(text);
                }
            }
            if !is_argument {
                self.annotate(name, range);
            }
        }
    }

    /// Returns the position of the text without the prefix.
    fn write_variable(&mut self, prefix: &str, text: &str, suffix: &str) -> Range<usize> {
        if text.is_empty() {
            return self.out.len()..self.out.len();
        }
        self.print_raw(prefix);
        self.print_raw(text);
        let end = self.out.len();
        self.print_raw(suffix);
        end - text.len()..end
    }
}

/// Looks up an argument such as `2` of `$2$`.
fn argument<'a>(digit: &str, arguments: &[&'a str], used: &mut usize) -> &'a str {
    let number: usize = digit.parse().unwrap_or(0);
    assert!(
        (1..=arguments.len()).contains(&number) && number <= *used + 1,
        "argument {digit} is missing or out of order"
    );
    *used = (*used).max(number);
    arguments[number - 1]
}

/// Splits a line into text and variables.
fn split_line(line: &str, delimiter: char) -> Vec<Chunk<'_>> {
    let mut chunks: Vec<Chunk> = Vec::new();
    let mut is_variable = false;
    let mut start = 0;
    for part in line.split(delimiter) {
        let end = start + part.len();
        // Names such as `_start$name` have a delimiter in them.
        let annotation = chunks
            .last()
            .filter(|last| !is_variable && last.is_variable)
            .filter(|last| matches!(last.text, "_start" | "_end"))
            .map(|last| last.text.len());
        if let Some(length) = annotation {
            chunks.pop();
            chunks.push(Chunk {
                text: &line[start - 1 - length..end],
                is_variable: true,
            });
            start = end + 1;
            continue;
        }
        if is_variable || !part.is_empty() {
            chunks.push(Chunk {
                text: part,
                is_variable,
            });
        }
        is_variable = !is_variable;
        start = end + 1;
    }
    assert!(is_variable, "unclosed variable name: {line:?}");
    chunks
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn raw_templates_take_the_indentation_of_the_printer() {
        // Arrange
        let mut printer = Printer::new();
        printer.indent();

        // Act
        printer.emit(
            vec![sub("name", "Foo"), sub("empty", "")],
            r#"
              class $name$ {
                $empty$
                int a;  //~ not written

                int $empty $b;
              };
            "#,
        );

        // Assert
        let expected = "  class Foo {\n    int a;  \n\n    int b;\n  };\n";
        assert_eq!(printer.into_string(), expected);
    }

    #[test]
    fn functions_write_with_the_indentation_of_their_line() {
        // Arrange
        let mut printer = Printer::new();

        // Act
        printer.emit(
            vec![
                sub("name", "Foo"),
                call("body", |p| p.emit(vec![], "$name$();\nBar();\n")),
            ],
            r#"
              {
                $body$;
              }
            "#,
        );

        // Assert
        assert_eq!(printer.into_string(), "{\n  Foo();\n  Bar();\n}\n");
    }

    #[test]
    fn annotations_have_the_place_of_the_text_without_spaces() {
        // Arrange
        let annotation = |index| Annotation {
            source_file: "a.proto".to_string(),
            path: vec![4, index],
            semantic: None,
        };
        let mut printer = Printer::new();

        // Act
        printer.with_annotations(vec![("outer", Some(annotation(1)))], |p| {
            p.emit(
                vec![
                    sub("outer", "Bar"),
                    sub("inner", "Foo").annotated_as(Some(annotation(0))),
                ],
                "class$ inner$;\n$outer$;\n",
            );
        });

        // Assert
        let (text, info) = printer.into_annotated();
        let found: Vec<_> = info
            .annotation
            .iter()
            .map(|a| (&a.path[..], a.begin, a.end))
            .collect();
        assert_eq!(text, "class Foo;\nBar;\n");
        let expected = [
            (&[4, 0][..], Some(6), Some(9)),
            (&[4, 1][..], Some(11), Some(14)),
        ];
        assert_eq!(found, expected);
    }

    #[test]
    fn parentheses_of_empty_calls_are_left_out() {
        // Arrange
        let mut printer = Printer::new();
        let variables = vec![
            sub("cast", "").conditional_function_call(),
            sub("other", "f").conditional_function_call(),
        ];

        // Act
        printer.emit(variables, "$cast$(a(b)) $other$(c)");

        // Assert
        assert_eq!(printer.into_string(), "a(b) f(c)");
    }

    #[test]
    fn printed_text_keeps_its_line_breaks() {
        // Arrange
        let mut printer = Printer::new();
        printer.indent();

        // Act
        printer.print(&[("a", "x"), ("b", "")], "$a$ $$\n$b$\n  y\n");

        // Assert
        assert_eq!(printer.into_string(), "  x $\n\n    y\n");
    }

    #[test]
    fn arguments_can_be_used_again() {
        // Arrange
        let mut printer = Printer::new();

        // Act
        printer.format("${1$$1$$}$ $2$ $1$", &["a", "b"]);

        // Assert
        assert_eq!(printer.into_string(), "a b a");
    }
}
