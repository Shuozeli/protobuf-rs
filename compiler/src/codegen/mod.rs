//! The code generators that `protoc` does not have.

#[cfg(any(feature = "prost", feature = "typescript", feature = "dataclass"))]
mod code_writer;
mod error;
#[cfg(feature = "dataclass")]
pub mod python_gen;
#[cfg(feature = "prost")]
pub mod rust_gen;
#[cfg(feature = "typescript")]
pub mod ts_gen;

pub use error::CodeGenError;
#[cfg(feature = "dataclass")]
pub use python_gen::generate_python;
#[cfg(feature = "prost")]
pub use rust_gen::generate_rust;
#[cfg(feature = "typescript")]
pub use ts_gen::generate_typescript;

use crate::generator::BuiltInGenerator;
use crate::schema::{Edition, FileDescriptorSet};
use std::collections::HashMap;

/// Newest edition that these generators know.
pub const MAXIMUM_EDITION: Edition = Edition::V2024;

/// Returns the names and contents of the files.
pub type Generate = fn(&FileDescriptorSet) -> Result<HashMap<String, String>, CodeGenError>;

/// The generators that are turned on.
pub const GENERATORS: &[BuiltInGenerator<Generate>] = &[
    #[cfg(feature = "dataclass")]
    BuiltInGenerator {
        flag: "--dataclass_out",
        option_flag: Some("--dataclass_opt"),
        help: "Generate Python dataclasses.",
        supports_editions: true,
        generate: generate_python,
    },
    #[cfg(feature = "typescript")]
    BuiltInGenerator {
        flag: "--nodejs_out",
        option_flag: Some("--nodejs_opt"),
        help: "Same as --ts_out.",
        supports_editions: true,
        generate: generate_typescript,
    },
    #[cfg(feature = "prost")]
    BuiltInGenerator {
        flag: "--prost_out",
        option_flag: Some("--prost_opt"),
        help: "Generate Rust types for prost.",
        supports_editions: true,
        generate: generate_rust,
    },
    #[cfg(feature = "typescript")]
    BuiltInGenerator {
        flag: "--ts_out",
        option_flag: Some("--ts_opt"),
        help: "Generate TypeScript interfaces.",
        supports_editions: true,
        generate: generate_typescript,
    },
];
