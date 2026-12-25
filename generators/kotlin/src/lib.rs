//! Generates Kotlin code, byte for byte like `protoc`.

mod dsl;
mod extensions;
mod field;
mod file;
mod message;
mod repeated_field;

use protoc_rs_analyzer::pool::FileId;
use protoc_rs_generator::{generate_each, parse_parameter, Output, Request};
use protoc_rs_java_generator::context::Context;
use protoc_rs_java_generator::options::Options;
use protoc_rs_schema::plugin::CodeGeneratorResponse;

pub fn generate(request: &Request) -> Result<CodeGeneratorResponse, String> {
    generate_each(request, |file, output| generate_file(request, file, output))
}

fn parse_options(parameter: &str) -> Result<Options, String> {
    let mut options = Options::default();
    for (key, value) in parse_parameter(parameter) {
        match key.as_str() {
            "mutable" => return Err("Mutable not supported by Kotlin generator".to_string()),
            "no_jvm_dsl" => options.is_multiplatform_dsl = true,
            _ if options.set(&key, &value)? => {}
            _ => return Err(format!("Unknown generator option: {key}")),
        }
    }
    Ok(options)
}

fn generate_file(request: &Request, file: FileId, output: &mut Output) -> Result<(), String> {
    let options = parse_options(request.parameter)?;
    let output_list_file = options.output_list_file.clone();
    let names = file::write(&Context::new(request.pool, file, options), output);
    if let Some(list) = output_list_file {
        let lines = names.into_iter().map(|name| name + "\n");
        output.add(list, lines.collect::<String>());
    }
    Ok(())
}
