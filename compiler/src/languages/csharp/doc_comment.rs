//! Comments from the source as XML documentation comments.

use crate::analyzer::pool::Element;
use crate::generator::{source_location, Printer};
use crate::languages::csharp::Context;

/// Escapes text for an XML element inside `/** ... */`.
fn escape_xml(text: &str) -> String {
    let mut result = String::with_capacity(text.len());
    let mut previous = '\0';
    for c in text.chars() {
        match c {
            '*' if previous == '/' => result.push_str("&#42;"),
            '/' if previous == '*' => result.push_str("&#47;"),
            '&' => result.push_str("&amp;"),
            '<' => result.push_str("&lt;"),
            _ => result.push(c),
        }
        previous = c;
    }
    result
}

/// Writes the comments of an element, with at most one blank line in a row.
pub(crate) fn write_doc_comment(context: Context, printer: &mut Printer, element: Element) {
    if context.options.strip_nonfunctional_codegen {
        return;
    }
    let path = context.pool.path_of(element);
    let Some(location) = source_location(context.pool, context.file, &path) else {
        return;
    };
    let comments = [&location.leading_comments, &location.trailing_comments];
    let mut comments = comments.into_iter().flatten();
    let Some(comment) = comments.find(|comment| !comment.is_empty()) else {
        return;
    };
    printer.print(&[], "/**\n * <summary>\n");
    let mut last_was_empty = false;
    for line in escape_xml(comment).split('\n') {
        if line.is_empty() {
            last_was_empty = true;
            continue;
        }
        if last_was_empty {
            printer.print(&[], " * \n");
        }
        last_was_empty = false;
        printer.print(&[("line", line)], " * $line$\n");
    }
    printer.print(&[], " * </summary>\n */\n");
}
