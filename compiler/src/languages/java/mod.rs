//! Generates Java code, byte for byte like `protoc`.

pub mod class_names;
pub mod context;
pub mod doc_comment;
pub mod features;
pub mod field_info;
pub mod java_type;
pub mod names;
pub mod options;
pub mod template;
pub mod variables;

mod bit_fields;
mod debug_string;
mod default_value;
mod enums;
mod extension_registry;
mod extensions;
mod file;
mod full;
mod headers;
mod large_enum;
mod lite;
mod map_types;
mod oneofs;
mod shared_code;
mod validation;

use crate::analyzer::pool::FileId;
use crate::generator::{generate_each, parse_parameter, Output, Request};
use crate::schema::plugin::CodeGeneratorResponse;

use crate::languages::java::context::Context;
use crate::languages::java::options::Options;

pub fn generate(request: &Request) -> Result<CodeGeneratorResponse, String> {
    generate_each(request, |file, output| generate_file(request, file, output))
}

fn parse_options(parameter: &str) -> Result<Options, String> {
    let mut options = Options::default();
    let mut has_mutable = false;
    for (key, value) in parse_parameter(parameter) {
        match key.as_str() {
            "mutable" => has_mutable = true,
            // Only makes a difference inside of protobuf itself.
            "bootstrap" => {}
            _ if options.set(&key, &value)? => {}
            _ => return Err(format!("Unknown generator option: {key}")),
        }
    }
    if has_mutable && options.enforce_lite {
        return Err("lite runtime generator option cannot be used with mutable API.".to_string());
    }
    if has_mutable {
        return Err("The generator option mutable is not supported.".to_string());
    }
    if !options.generate_shared_code {
        options.generate_immutable_code = true;
    }
    Ok(options)
}

fn generate_file(request: &Request, file: FileId, output: &mut Output) -> Result<(), String> {
    let options = parse_options(request.parameter)?;
    let output_list_file = options.output_list_file.clone();
    let annotation_list_file = options.annotation_list_file.clone();
    let mut names = Vec::new();
    if options.generate_immutable_code {
        let context = Context::new(request.pool, file, options);
        validation::check(&context)?;
        names = file::write(&context, output);
    }
    if let Some(list) = output_list_file {
        let lines = names.into_iter().map(|name| name + "\n");
        output.add(list, lines.collect::<String>());
    }
    if let Some(list) = annotation_list_file {
        output.add(list, "");
    }
    Ok(())
}
