//! Generates PHP code, byte for byte like `protoc`.
//!
//! There is a file for every message and enum, and one with the descriptor
//! of the `.proto` file, called metadata.

mod c_templates;
mod c_types;
mod debug_string;
mod doc_comment;
mod enums;
mod field;
mod json_name;
mod message;
mod metadata;
mod names;
mod type_names;

use protoc_rs_analyzer::pool::{DescriptorPool, FileId};
use protoc_rs_generator::{Output, Printer, Request};
use protoc_rs_schema::plugin::CodeGeneratorResponse;

const DESCRIPTOR_FILE: &str = "google/protobuf/descriptor.proto";
const C_TYPES_FILE: &str = "../ext/google/protobuf/wkt.inc";

/// Characters that would end the names in the generated code.
const BANNED_CHARACTERS: &str = ";{}()'\"`$#=<>|&[]/\n\r!?*~^%@,\0";

#[derive(Default)]
struct Options {
    /// Generates the classes for `descriptor.proto` that the runtime uses.
    is_internal: bool,
    /// Puts the descriptors of all dependencies into one metadata file.
    aggregates_metadata: bool,
    /// Packages of the files to aggregate. Empty for all.
    aggregated_packages: Vec<String>,
    generates_c_types: bool,
}

impl Options {
    fn parse(text: &str) -> Result<Self, String> {
        let mut options = Self::default();
        for option in text.split(',').filter(|option| !option.is_empty()) {
            let mut parts = option.split('=').filter(|part| !part.is_empty());
            let name = parts.next().unwrap_or_default();
            match name {
                _ if name.starts_with("aggregate_metadata") => {
                    let packages = parts
                        .next()
                        .ok_or_else(|| format!("Codegen option needs a value: {name}"))?;
                    options.aggregates_metadata = true;
                    let packages = packages.split('#').map(str::to_string);
                    options.aggregated_packages.extend(packages);
                }
                "internal" => options.is_internal = true,
                "internal_generate_c_wkt" => options.generates_c_types = true,
                _ => return Err(format!("Unknown codegen option: {name}")),
            }
        }
        Ok(options)
    }
}

#[derive(Clone, Copy)]
struct Context<'a> {
    pool: &'a DescriptorPool,
    file: FileId,
    options: &'a Options,
}

/// PHP names start with `$`, so variables in templates are written as
/// `^name^`.
fn new_printer() -> Printer {
    Printer::with_spaces_per_indent(4).with_delimiter('^')
}

fn check_names(pool: &DescriptorPool, file: FileId) -> Result<(), String> {
    let Some(options) = &pool[file].settings.options else {
        return Ok(());
    };
    let names = [
        ("php_namespace", &options.php_namespace),
        ("php_metadata_namespace", &options.php_metadata_namespace),
        ("php_class_prefix", &options.php_class_prefix),
    ];
    for (option, name) in names {
        let name = name.as_deref().unwrap_or_default();
        if let Some(c) = name.chars().find(|c| BANNED_CHARACTERS.contains(*c)) {
            return Err(format!(
                "Invalid character in PHP option {option}: character '{c}' is not allowed \
                 because it could enable code injection."
            ));
        }
    }
    Ok(())
}

fn generate_file(context: Context, output: &mut Output) -> Result<(), String> {
    let file = &context.pool[context.file];
    if context.options.is_internal && file.name != DESCRIPTOR_FILE {
        return Err(format!(
            "Can only generate PHP code for {DESCRIPTOR_FILE}.\n"
        ));
    }
    check_names(context.pool, context.file)?;
    let name = names::metadata_file_name(context.pool, context.file, context.options.is_internal);
    output.add(name, metadata::generate(context));
    for id in &file.messages {
        message::generate(context, *id, output)?;
    }
    for id in &file.enums {
        enums::generate(context, *id, output)?;
    }
    Ok(())
}

pub fn generate(request: &Request) -> Result<CodeGeneratorResponse, String> {
    let options = Options::parse(request.parameter)?;
    let mut output = Output::default();
    if options.generates_c_types {
        output.add(C_TYPES_FILE, c_types::generate(request.pool, request.files));
    }
    for file in request.files {
        let context = Context {
            pool: request.pool,
            file: *file,
            options: &options,
        };
        generate_file(context, &mut output)?;
    }
    Ok(output.into_response())
}
