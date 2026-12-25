//! The code generators of `protoc`. Each has a Cargo feature with its name.

#[cfg(feature = "cpp")]
pub mod cpp;
#[cfg(feature = "csharp")]
pub mod csharp;
#[cfg(feature = "java")]
pub mod java;
#[cfg(feature = "kotlin")]
pub mod kotlin;
#[cfg(feature = "objc")]
pub mod objc;
#[cfg(feature = "php")]
pub mod php;
#[cfg(feature = "python")]
pub mod python;
#[cfg(feature = "ruby")]
pub mod ruby;
#[cfg(feature = "rust")]
pub mod rust;

use crate::generator::{BuiltInGenerator, Generate};

/// The generators that are turned on.
pub const GENERATORS: &[BuiltInGenerator<Generate>] = &[
    #[cfg(feature = "cpp")]
    BuiltInGenerator {
        flag: "--cpp_out",
        option_flag: Some("--cpp_opt"),
        help: "Generate C++ header and source.",
        supports_editions: true,
        generate: cpp::generate,
    },
    #[cfg(feature = "csharp")]
    BuiltInGenerator {
        flag: "--csharp_out",
        option_flag: Some("--csharp_opt"),
        help: "Generate C# source file.",
        supports_editions: true,
        generate: csharp::generate,
    },
    #[cfg(feature = "java")]
    BuiltInGenerator {
        flag: "--java_out",
        option_flag: Some("--java_opt"),
        help: "Generate Java source file.",
        supports_editions: true,
        generate: java::generate,
    },
    #[cfg(feature = "kotlin")]
    BuiltInGenerator {
        flag: "--kotlin_out",
        option_flag: Some("--kotlin_opt"),
        help: "Generate Kotlin file.",
        supports_editions: true,
        generate: kotlin::generate,
    },
    #[cfg(feature = "objc")]
    BuiltInGenerator {
        flag: "--objc_out",
        option_flag: Some("--objc_opt"),
        help: "Generate Objective-C header and source.",
        supports_editions: true,
        generate: objc::generate,
    },
    #[cfg(feature = "php")]
    BuiltInGenerator {
        flag: "--php_out",
        option_flag: Some("--php_opt"),
        help: "Generate PHP source file.",
        supports_editions: true,
        generate: php::generate,
    },
    #[cfg(feature = "python")]
    BuiltInGenerator {
        flag: "--pyi_out",
        option_flag: None,
        help: "Generate python pyi stub.",
        supports_editions: true,
        generate: python::generate_pyi,
    },
    #[cfg(feature = "python")]
    BuiltInGenerator {
        flag: "--python_out",
        option_flag: Some("--python_opt"),
        help: "Generate Python source file.",
        supports_editions: true,
        generate: python::generate,
    },
    #[cfg(feature = "ruby")]
    BuiltInGenerator {
        flag: "--rbs_out",
        option_flag: Some("--rbs_opt"),
        help: "Generate RBS type definition.",
        supports_editions: false,
        generate: ruby::generate_rbs,
    },
    #[cfg(feature = "ruby")]
    BuiltInGenerator {
        flag: "--ruby_out",
        option_flag: Some("--ruby_opt"),
        help: "Generate Ruby source file.",
        supports_editions: true,
        generate: ruby::generate,
    },
    #[cfg(feature = "rust")]
    BuiltInGenerator {
        flag: "--rust_out",
        option_flag: Some("--rust_opt"),
        help: "Generate Rust sources.",
        supports_editions: true,
        generate: rust::generate,
    },
];
