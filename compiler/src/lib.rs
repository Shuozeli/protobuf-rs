//! The `protoc` command line.

mod arguments;
mod checks;
mod command;
mod descriptor_sets;
mod encoding;
mod error_printer;
mod feature_extensions;
mod files;
mod free_numbers;
mod generators;
mod output;
mod plugin;
mod program;
pub mod source_tree;
mod symbol_index;
mod zip;

pub use feature_extensions::FeatureExtensions;
pub use generators::{generate, CustomGenerator, GenerateCustom};
pub use program::Program;

use protoc_rs_schema::plugin::Version;

/// The release of `protoc` this program behaves like.
const PROTOC_VERSION: &str = "37.1";

/// Version that plugins are told.
fn compiler_version() -> Version {
    Version {
        major: Some(7),
        minor: Some(37),
        patch: Some(1),
        suffix: Some(String::new()),
        ..Default::default()
    }
}

/// The command cannot go on. The reason has been printed.
#[derive(Debug)]
struct Failed;

/// Text of an I/O error as C programs print it.
fn error_text(error: &std::io::Error) -> String {
    let text = error.to_string();
    match text.rfind(" (os error ") {
        Some(end) => text[..end].to_string(),
        None => text,
    }
}
