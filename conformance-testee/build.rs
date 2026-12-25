//! Generates the messages of the conformance tests with this compiler.

use std::collections::BTreeMap;
use std::error::Error;
use std::path::{Path, PathBuf};

use protoc_rs_analyzer::FileResolver;
use protoc_rs_codegen::RuntimeCodeGenOptions;

const FILES: [&str; 8] = [
    "conformance.proto",
    "google/protobuf/test_messages_proto2.proto",
    "google/protobuf/test_messages_proto3.proto",
    "test_messages_edition2023.proto",
    "test_messages_edition2026.proto",
    "test_messages_edition_unstable.proto",
    "test_messages_proto2_editions.proto",
    "test_messages_proto3_editions.proto",
];

struct TestData(Vec<PathBuf>);

impl FileResolver for TestData {
    fn resolve(&self, name: &str) -> Option<String> {
        let mut directories = self.0.iter();
        directories.find_map(|directory| std::fs::read_to_string(directory.join(name)).ok())
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    let root = std::env::var("CARGO_MANIFEST_DIR")?;
    let testdata = Path::new(&root).join("../testdata");
    println!("cargo:rerun-if-changed={}", testdata.display());
    let resolver = TestData(vec![
        testdata.join("conformance"),
        testdata.join("official/protos"),
    ]);
    let files = protoc_rs_analyzer::analyze_files(&FILES, &resolver)?;
    let options = RuntimeCodeGenOptions {
        json: true,
        json_feature: None,
    };
    let sources = protoc_rs_codegen::generate_rust_runtime_with_options(&files, &options)?;
    let mut root = Module::default();
    for (name, source) in sources {
        let package = name.trim_end_matches(".rs");
        // The crate `protoc-rs-wkt` has these.
        if package.starts_with("google.") || package.starts_with("pb.") {
            continue;
        }
        let mut module = &mut root;
        for part in package.split('.') {
            module = module.children.entry(part.to_string()).or_default();
        }
        module.source = source;
    }
    let output = std::env::var("OUT_DIR")?;
    std::fs::write(Path::new(&output).join("messages.rs"), root.to_source())?;
    Ok(())
}

/// Code of a package and of the packages in it.
#[derive(Default)]
struct Module {
    source: String,
    children: BTreeMap<String, Module>,
}

impl Module {
    fn to_source(&self) -> String {
        // Attributes for the whole file cannot be in a file for `include!`.
        let lines = self.source.lines();
        let lines = lines.filter(|line| !line.starts_with("#![") && !line.starts_with("//"));
        let mut source = lines.collect::<Vec<_>>().join("\n");
        for (name, module) in &self.children {
            source.push_str(&format!(
                "\npub mod {name} {{\n{}\n}}\n",
                module.to_source()
            ));
        }
        source
    }
}
