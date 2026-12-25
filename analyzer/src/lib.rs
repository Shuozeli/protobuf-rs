//! Links and checks `.proto` files the way `protoc` does.
//!
//! [`compile`] gives access to linked descriptors and to all messages;
//! [`analyze`] and [`analyze_files`] return a finished descriptor set or the
//! first error.

mod builder;
mod builtin;
mod copy_to;
pub mod dynamic;
pub mod features;
mod importer;
pub mod names;
pub mod pool;
pub mod problem;
mod retention;
pub mod text_format;
mod well_known;

pub use builder::{BuildConfig, ExtensionDeclarations, PoolBuilder};
pub use builtin::pool as builtin_pool;
pub use importer::{
    compile, Compilation, Diagnostic, DiagnosticSink, FileResolver, SourceDatabase, TransitiveFiles,
};
pub use problem::Severity;
pub use retention::strip_source_retention_options;
pub use well_known::{CombinedResolver, WellKnownResolver};

use protoc_rs_schema::{FileDescriptorSet, Position, Span};

const INPUT_NAME: &str = "<input>";

/// The first error in a set of files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalyzeError {
    pub message: String,
    pub file: Option<String>,
    pub span: Option<Span>,
}

impl std::fmt::Display for AnalyzeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        if let Some(file) = &self.file {
            write!(f, "{file}:")?;
        }
        if let Some(span) = &self.span {
            write!(f, "{}:{}:", span.start.line, span.start.column)?;
        }
        if self.file.is_some() || self.span.is_some() {
            f.write_str(" ")?;
        }
        f.write_str(&self.message)
    }
}

impl std::error::Error for AnalyzeError {}

impl From<Diagnostic> for AnalyzeError {
    fn from(diagnostic: Diagnostic) -> Self {
        let line = usize::try_from(diagnostic.line).ok();
        let column = usize::try_from(diagnostic.column).unwrap_or(0);
        Self {
            message: diagnostic.message,
            file: Some(diagnostic.file),
            span: line.map(|line| Span::point(Position::new(line + 1, column + 1, 0))),
        }
    }
}

struct SingleSource<'a>(&'a str);

impl FileResolver for SingleSource<'_> {
    fn resolve(&self, name: &str) -> Option<String> {
        (name == INPUT_NAME).then(|| self.0.to_string())
    }
}

/// Compiles one source text, which can only import the files that come with
/// `protoc`.
pub fn analyze(source: &str) -> Result<FileDescriptorSet, AnalyzeError> {
    analyze_files(&[INPUT_NAME], &SingleSource(source))
}

/// Compiles files and everything they import. Files the resolver does not have
/// are looked up among those that come with `protoc`. Every file comes after
/// its imports.
pub fn analyze_files(
    root_files: &[&str],
    resolver: &dyn FileResolver,
) -> Result<FileDescriptorSet, AnalyzeError> {
    let resolver = CombinedResolver::new(resolver);
    let compilation = compile(root_files, &resolver, BuildConfig::default());
    let mut diagnostics = compilation.diagnostics.into_iter();
    if let Some(error) = diagnostics.find(|d| d.severity == Severity::Error) {
        return Err(error.into());
    }
    let pool = &compilation.pool;
    let mut files = TransitiveFiles::default();
    for file in &compilation.files {
        if !pool.fields_with_reserved_numbers(*file).is_empty() {
            return Err(AnalyzeError {
                message: pool::reserved_number_message(),
                file: Some(pool[*file].name.clone()),
                span: None,
            });
        }
        files.add(pool, *file);
    }
    let file = files.ordered.into_iter().map(|id| {
        let mut proto = pool.file_proto(id);
        pool.add_json_names(id, &mut proto);
        proto.source_code_info = pool[id].source_code_info.clone();
        proto
    });
    Ok(FileDescriptorSet {
        file: file.collect(),
        ..Default::default()
    })
}
