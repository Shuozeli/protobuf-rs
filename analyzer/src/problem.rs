//! Messages about invalid files, and where the builder gets files from.

use protoc_rs_parser::ErrorLocation;
use protoc_rs_schema::FileDescriptorProto;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Severity {
    Error,
    Warning,
}

/// The part of a file a message is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Place {
    /// An element, by its path in `FileDescriptorProto`.
    Element(Vec<i32>, ErrorLocation),
    /// The import of the named file.
    Import(String),
}

/// An error or warning found after parsing.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Problem {
    pub file: String,
    pub place: Place,
    /// Full name of what the message is about, if that is not the element at
    /// `place`.
    pub subject: Option<String>,
    pub severity: Severity,
    pub message: String,
}

/// Source of parsed files, and receiver of messages about them.
pub trait FileDatabase {
    /// Returns a file, or `None` when it does not exist or has syntax errors.
    /// Syntax errors are always reported. That the file does not exist is only
    /// reported when `report_missing` is set.
    fn find_file(&mut self, name: &str, report_missing: bool) -> Option<FileDescriptorProto>;

    /// Finds the file that declares a symbol without knowing its name. Only
    /// sets of finished descriptors can answer this.
    fn find_file_containing_symbol(&mut self, _full_name: &str) -> Option<FileDescriptorProto> {
        None
    }

    /// Whether there are any files to find. Without them, all imports have to
    /// be in the pool already.
    fn has_files(&self) -> bool {
        true
    }

    fn report(&mut self, problem: Problem);
}
