//! A replacement for `protoc` in pure Rust.
//!
//! [`Program`] is the command line. [`parser`] and [`analyzer`] read and check
//! `.proto` files, [`languages`] and [`codegen`] have the code generators.

pub mod analyzer;
mod arguments;
mod checks;
pub mod codegen;
mod command;
mod descriptor_sets;
mod encoding;
mod error_printer;
mod feature_extensions;
mod files;
mod free_numbers;
pub mod generator;
mod generators;
pub mod languages;
mod output;
pub mod parser;
mod plugin;
mod program;
pub mod schema;
pub mod source_tree;
mod symbol_index;
mod zip;

pub use feature_extensions::FeatureExtensions;
pub use generators::{generate, CustomGenerator, GenerateCustom};
pub use program::Program;

use crate::schema::plugin::Version;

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
