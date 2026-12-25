//! Prints messages about source files.

use protoc_rs_analyzer::{Diagnostic, DiagnosticSink, Severity};
use std::cell::Cell;

use crate::source_tree::SourceTree;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub(crate) enum ErrorFormat {
    #[default]
    Gcc,
    Msvs,
}

pub(crate) struct ErrorPrinter<'t> {
    format: ErrorFormat,
    source_tree: Option<&'t SourceTree>,
    found_errors: Cell<bool>,
    found_warnings: Cell<bool>,
}

impl<'t> ErrorPrinter<'t> {
    pub(crate) fn new(format: ErrorFormat, source_tree: Option<&'t SourceTree>) -> Self {
        Self {
            format,
            source_tree,
            found_errors: Cell::new(false),
            found_warnings: Cell::new(false),
        }
    }

    pub(crate) fn found_errors(&self) -> bool {
        self.found_errors.get()
    }

    pub(crate) fn found_warnings(&self) -> bool {
        self.found_warnings.get()
    }

    /// Prints a message about a whole file, found after it was compiled. It
    /// does not count for [`Self::found_errors`].
    pub(crate) fn print_about_file(&self, file: &str, severity: Severity, message: &str) {
        self.print(&Diagnostic {
            file: file.to_string(),
            line: -1,
            column: 0,
            severity,
            message: message.to_string(),
        });
    }

    fn print(&self, diagnostic: &Diagnostic) {
        let disk_file = self
            .source_tree
            .and_then(|tree| tree.disk_file(&diagnostic.file).ok());
        let mut place = disk_file.unwrap_or_else(|| diagnostic.file.clone());
        let is_warning = diagnostic.severity == Severity::Warning;
        if diagnostic.line != -1 {
            let (line, column) = (diagnostic.line + 1, diagnostic.column + 1);
            let kind = if is_warning { "warning" } else { "error" };
            place.push_str(&match self.format {
                ErrorFormat::Gcc => format!(":{line}:{column}"),
                ErrorFormat::Msvs => format!("({line}) : {kind} in column={column}"),
            });
        }
        let label = if is_warning { "warning: " } else { "" };
        eprintln!("{place}: {label}{}", diagnostic.message);
    }
}

impl DiagnosticSink for ErrorPrinter<'_> {
    fn report(&self, diagnostic: Diagnostic) {
        match diagnostic.severity {
            Severity::Error => self.found_errors.set(true),
            Severity::Warning => self.found_warnings.set(true),
        }
        self.print(&diagnostic);
    }
}
