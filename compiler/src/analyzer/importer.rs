//! Compiles `.proto` source files and everything they import.

use crate::parser::SourceLocationTable;
use crate::schema::FileDescriptorProto;
use std::cell::RefCell;
use std::collections::{HashMap, HashSet};

use crate::analyzer::builder::{BuildConfig, PoolBuilder};
use crate::analyzer::pool::{DescriptorPool, FileId};
use crate::analyzer::problem::{FileDatabase, Place, Problem, Severity};

/// Gives access to source files by the name used in `import`.
pub trait FileResolver {
    /// Text of a file, or `None` when there is no such file.
    fn resolve(&self, name: &str) -> Option<String>;

    /// Bytes of a file, or the reason why there are none.
    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let text = self.resolve(name);
        text.map(String::into_bytes)
            .ok_or_else(|| "File not found.".to_string())
    }
}

/// A message about a source file. Lines and columns start at 0; the line is
/// -1 when the message is about the whole file.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Diagnostic {
    pub file: String,
    pub line: i32,
    pub column: i32,
    pub severity: Severity,
    pub message: String,
}

/// Result of [`compile`].
pub struct Compilation {
    pub pool: DescriptorPool,
    /// The requested files, up to the first one with errors.
    pub files: Vec<FileId>,
    pub diagnostics: Vec<Diagnostic>,
}

impl Compilation {
    pub fn has_errors(&self) -> bool {
        self.diagnostics
            .iter()
            .any(|d| d.severity == Severity::Error)
    }
}

/// Receives messages in the order they come up.
pub trait DiagnosticSink {
    fn report(&self, diagnostic: Diagnostic);
}

/// Files that are parsed when they are first needed.
pub struct SourceDatabase<'r> {
    resolver: &'r dyn FileResolver,
    sink: &'r dyn DiagnosticSink,
    /// Has the files the resolver does not have.
    fallback: Option<&'r mut dyn FileDatabase>,
    locations: HashMap<String, SourceLocationTable>,
}

impl<'r> SourceDatabase<'r> {
    pub fn new(
        resolver: &'r dyn FileResolver,
        sink: &'r dyn DiagnosticSink,
        fallback: Option<&'r mut dyn FileDatabase>,
    ) -> Self {
        Self {
            resolver,
            sink,
            fallback,
            locations: HashMap::new(),
        }
    }
}

impl FileDatabase for SourceDatabase<'_> {
    fn find_file(&mut self, name: &str, report_missing: bool) -> Option<FileDescriptorProto> {
        let source = match self.resolver.read(name) {
            Ok(source) => source,
            Err(message) => {
                let fallback = self.fallback.as_mut();
                if let Some(file) = fallback.and_then(|f| f.find_file(name, false)) {
                    return Some(file);
                }
                if report_missing {
                    self.sink.report(Diagnostic {
                        file: name.to_string(),
                        line: -1,
                        column: 0,
                        severity: Severity::Error,
                        message,
                    });
                }
                return None;
            }
        };
        let parsed = crate::parser::parse_file(&source);
        let has_errors = parsed.has_errors();
        for diagnostic in parsed.diagnostics {
            self.sink.report(Diagnostic {
                file: name.to_string(),
                line: diagnostic.line,
                column: diagnostic.column,
                severity: match diagnostic.is_warning {
                    true => Severity::Warning,
                    false => Severity::Error,
                },
                message: diagnostic.message,
            });
        }
        if has_errors {
            return None;
        }
        self.locations.insert(name.to_string(), parsed.locations);
        let mut file = parsed.file;
        file.name = Some(name.to_string());
        Some(file)
    }

    fn report(&mut self, problem: Problem) {
        let table = self.locations.get(&problem.file);
        let position = table.and_then(|table| match &problem.place {
            Place::Element(path, location) => table.find(path, *location),
            Place::Import(name) => table.find_import(name),
        });
        let (line, column) = position.unwrap_or((-1, 0));
        self.sink.report(Diagnostic {
            file: problem.file,
            line,
            column,
            severity: problem.severity,
            message: problem.message,
        });
    }
}

#[derive(Default)]
struct CollectedDiagnostics {
    diagnostics: RefCell<Vec<Diagnostic>>,
}

impl DiagnosticSink for CollectedDiagnostics {
    fn report(&self, diagnostic: Diagnostic) {
        self.diagnostics.borrow_mut().push(diagnostic);
    }
}

/// Compiles files in the given order and stops at the first one with errors.
pub fn compile(names: &[&str], resolver: &dyn FileResolver, config: BuildConfig) -> Compilation {
    let collected = CollectedDiagnostics::default();
    let mut database = SourceDatabase::new(resolver, &collected, None);
    let mut builder = PoolBuilder::new(&mut database, config);
    for name in names {
        builder.add_direct_input_file(name, Severity::Warning);
    }
    let files = names
        .iter()
        .map_while(|name| builder.find_file(name))
        .collect();
    let pool = builder.into_pool();
    Compilation {
        pool,
        files,
        diagnostics: collected.diagnostics.into_inner(),
    }
}

/// Files with their imports, every file after what it imports.
#[derive(Default)]
pub struct TransitiveFiles {
    pub ordered: Vec<FileId>,
    seen: HashSet<FileId>,
}

impl TransitiveFiles {
    /// Leaves out a file, and what only this file imports.
    pub fn skip(&mut self, file: FileId) {
        self.seen.insert(file);
    }

    /// Adds a file after its imports.
    pub fn add(&mut self, pool: &DescriptorPool, file: FileId) {
        if !self.seen.insert(file) {
            return;
        }
        for import in &pool[file].dependencies {
            self.add(pool, *import);
        }
        self.ordered.push(file);
    }

    /// Adds the files a file imports with `import option`.
    pub fn add_option_imports(&mut self, pool: &DescriptorPool, file: FileId) {
        let names = pool[file].option_dependencies.iter();
        for import in names.filter_map(|name| pool.find_file(name)) {
            self.add(pool, import);
        }
    }
}
