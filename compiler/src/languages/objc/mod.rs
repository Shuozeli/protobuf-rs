//! Generates Objective-C code, byte for byte like `protoc`.

mod comments;
mod context;
mod dependencies;
mod enumeration;
mod extension;
mod field;
mod field_types;
mod file;
mod import_writer;
mod line_file;
mod message;
mod names;
mod oneof;
mod options;
mod prefixes;
mod reserved_words;
mod text_format;

use crate::generator::{Output, Request};
use crate::languages::objc::context::Context;
use crate::languages::objc::dependencies::ExtensionDependencies;
use crate::languages::objc::file::FileGenerator;
use crate::languages::objc::names::{file_path, is_bundled_file, Names};
use crate::languages::objc::options::{Environment, Options};
use crate::languages::objc::prefixes::Prefixes;
use crate::schema::plugin::CodeGeneratorResponse;
use std::collections::HashSet;

pub fn generate(request: &Request) -> Result<CodeGeneratorResponse, String> {
    let environment = |name: &str| {
        let value = std::env::var_os(name)?;
        Some(value.to_string_lossy().into_owned())
    };
    generate_with_environment(request, &environment)
}

fn generate_with_environment(
    request: &Request,
    environment: Environment,
) -> Result<CodeGeneratorResponse, String> {
    let pool = request.pool;
    let options = Options::parse(request.parameter, environment)?;
    let skipped_sources = SkippedSources::from_environment(environment)?;
    options.check_annotations()?;
    options.validation.validate(pool, request.files)?;
    let names = Names::new(pool, Prefixes::new(&options.prefixes));
    let mut dependencies = ExtensionDependencies::new(pool, !options.strip_custom_options);
    let mut output = Output::default();
    for id in request.files {
        let file = &pool[*id];
        let context = Context::new(&options, &names, *id);
        let extension_files = dependencies.minimal_files(*id);
        let generator = FileGenerator::new(&context, *id, extension_files)?;
        let path = file_path(file);
        output.add(format!("{path}.pbobjc.h"), generator.header());
        if skipped_sources.contain(&file.name) {
            continue;
        }
        if !options.multi_source {
            output.add(format!("{path}.pbobjc.m"), generator.source());
            continue;
        }
        if is_bundled_file(file) {
            let message = "error: Bundled protos aren't expected to use multi source generation.";
            return Err(message.to_string());
        }
        let mut sources = vec![generator.global_source()];
        if generator.has_enums() {
            sources.push(generator.enum_source());
        }
        sources.extend((0..generator.message_count()).map(|i| generator.message_source(i)));
        for (i, source) in sources.into_iter().enumerate() {
            output.add(format!("{path}.out/{i}.pbobjc.m"), source);
        }
    }
    Ok(output.into_response())
}

/// Files that only get a header.
enum SkippedSources {
    All,
    Files(HashSet<String>),
}

impl SkippedSources {
    fn from_environment(environment: Environment) -> Result<Self, String> {
        let list = environment("GPB_OBJC_SKIP_IMPLS_FILE");
        let files = match list {
            Some(path) => std::fs::read_to_string(path)
                .map_err(|_| "error: Failed to open GPB_OBJC_SKIP_IMPLS_FILE file")?,
            None => String::new(),
        };
        if environment("GPB_OBJC_HEADERS_ONLY").is_some() {
            return Ok(Self::All);
        }
        Ok(Self::Files(files.split('\n').map(str::to_string).collect()))
    }

    fn contain(&self, file: &str) -> bool {
        match self {
            Self::All => true,
            Self::Files(files) => files.contains(file),
        }
    }
}
