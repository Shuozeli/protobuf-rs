//! Writes the imports of generated files.

use crate::analyzer::pool::File;
use crate::generator::{call, sub, Printer};
use crate::languages::objc::line_file::{read_lines, trim_spaces};
use crate::languages::objc::names::{file_base_name, file_path, is_bundled_file};
use crate::languages::objc::options::Options;
use std::cell::OnceCell;
use std::collections::HashMap;

const HEADER_EXTENSION: &str = ".pbobjc.h";

/// Reads lines such as `Framework: a.proto, dir/b.proto` and returns the
/// framework of each file.
fn read_frameworks(path: &str) -> HashMap<String, String> {
    let mut frameworks: HashMap<String, String> = HashMap::new();
    let result = read_lines(path, |line| {
        let (framework, files) = line.split_once(':').ok_or_else(|| {
            format!("Framework/proto file mapping line without colon sign: '{line}'.")
        })?;
        let framework = trim_spaces(framework);
        let files = files.split(',').map(trim_spaces);
        for file in files.filter(|file| !file.is_empty()) {
            if let Some(previous) = frameworks.get(file) {
                eprintln!(
                    "warning: duplicate proto file reference, replacing framework entry for \
                     '{file}' with '{framework}' (was '{previous}')."
                );
            }
            if file.contains(' ') {
                eprintln!(
                    "note: framework mapping file had a proto file with a space in, hopefully \
                     that isn't a missing comma: '{file}'"
                );
            }
            frameworks.insert(file.to_string(), framework.to_string());
        }
        Ok(())
    });
    if let Err(error) = result {
        eprintln!("error parsing {path} : {error}");
    }
    frameworks
}

/// Collects the imports of one generated file.
pub struct ImportWriter<'a> {
    options: &'a Options,
    /// Whether the file is part of the runtime library.
    is_bundled: bool,
    /// Frameworks by `.proto` file.
    frameworks: OnceCell<HashMap<String, String>>,
    runtime_imports: Vec<String>,
    framework_imports: Vec<String>,
    other_imports: Vec<String>,
}

impl<'a> ImportWriter<'a> {
    pub fn new(options: &'a Options, is_bundled: bool) -> Self {
        Self {
            options,
            is_bundled,
            frameworks: OnceCell::new(),
            runtime_imports: Vec::new(),
            framework_imports: Vec::new(),
            other_imports: Vec::new(),
        }
    }

    pub fn add_runtime_import(&mut self, header: &str) {
        self.runtime_imports.push(header.to_string());
    }

    /// Adds the header for a `.proto` file.
    pub fn add_file(&mut self, file: &File) {
        let base_name = file_base_name(file);
        if is_bundled_file(file) {
            // Other files get these from the header of the whole library.
            if self.is_bundled {
                let header = format!("GPB{base_name}{HEADER_EXTENSION}");
                self.runtime_imports.push(header);
            }
            return;
        }
        let mapped = self.framework_of(file);
        let framework = match mapped.is_empty() {
            true => self.options.framework.clone(),
            false => mapped,
        };
        if framework.is_empty() {
            let path = file_path(file);
            self.other_imports.push(format!("{path}{HEADER_EXTENSION}"));
        } else {
            let header = format!("{framework}/{base_name}{HEADER_EXTENSION}");
            self.framework_imports.push(header);
        }
    }

    fn framework_of(&self, file: &File) -> String {
        let frameworks = self.frameworks.get_or_init(|| {
            let path = self.options.framework_mappings_path.as_str();
            match path {
                "" => HashMap::new(),
                _ => read_frameworks(path),
            }
        });
        frameworks.get(&file.name).cloned().unwrap_or_default()
    }

    pub fn print_file_imports(&self, p: &mut Printer) {
        for header in &self.framework_imports {
            p.emit(vec![sub("header", header)], "#import <$header$>\n");
        }
        print_plain_imports(p, &self.other_imports);
    }

    pub fn print_runtime_imports(&self, p: &mut Printer) {
        let prefix = &self.options.runtime_import_prefix;
        if !prefix.is_empty() {
            for header in &self.runtime_imports {
                p.emit(
                    vec![sub("import_prefix", prefix), sub("header", header)],
                    "#import \"$import_prefix$/$header$\"\n",
                );
            }
            return;
        }
        if self.is_bundled {
            print_plain_imports(p, &self.runtime_imports);
            return;
        }
        p.emit(
            vec![
                call("framework_imports", |p| {
                    for header in &self.runtime_imports {
                        p.emit(vec![sub("header", header)], "#import <Protobuf/$header$>\n");
                    }
                }),
                call("raw_imports", |p| {
                    print_plain_imports(p, &self.runtime_imports);
                }),
            ],
            r#"
              // This CPP symbol can be defined to use imports that match up to the framework
              // imports needed when using CocoaPods.
              #if !defined(GPB_USE_PROTOBUF_FRAMEWORK_IMPORTS)
               #define GPB_USE_PROTOBUF_FRAMEWORK_IMPORTS 0
              #endif

              #if GPB_USE_PROTOBUF_FRAMEWORK_IMPORTS
               $framework_imports$
              #else
               $raw_imports$
              #endif
            "#,
        );
    }
}

fn print_plain_imports(p: &mut Printer, headers: &[String]) {
    for header in headers {
        p.emit(vec![sub("header", header)], "#import \"$header$\"\n");
    }
}
