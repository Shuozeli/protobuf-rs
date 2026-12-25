//! Generates Python code, byte for byte like `protoc`.

mod descriptor_proto;
mod module;
mod names;
mod pyi;

use protoc_rs_generator::{generate_each, parse_parameter, Request};
use protoc_rs_schema::plugin::CodeGeneratorResponse;

/// Accepted, but the locations it asks for are not part of any output.
const ANNOTATE_CODE: &str = "annotate_code";
const STRIP_NONFUNCTIONAL_CODEGEN: &str = "experimental_strip_nonfunctional_codegen";

#[derive(Default)]
struct ModuleOptions {
    /// Writes a `.pyi` file next to the module.
    generates_pyi: bool,
    pyi: pyi::Options,
}

impl ModuleOptions {
    /// If there are several unknown options, the error is about the last one.
    fn parse(parameter: &str) -> Result<Self, String> {
        let mut options = Self::default();
        let mut result = Ok(());
        for (key, _) in parse_parameter(parameter) {
            match key.as_str() {
                "pyi_out" => options.generates_pyi = true,
                ANNOTATE_CODE => {}
                STRIP_NONFUNCTIONAL_CODEGEN => options.pyi.strips_nonfunctional_codegen = true,
                _ => result = Err(unknown_option(&key)),
            }
        }
        result.map(|()| options)
    }
}

fn unknown_option(key: &str) -> String {
    format!("Unknown generator option: {key}")
}

/// Generates `_pb2.py` files.
pub fn generate(request: &Request) -> Result<CodeGeneratorResponse, String> {
    generate_each(request, |file, output| {
        let options = ModuleOptions::parse(request.parameter)?;
        if options.generates_pyi {
            let text = pyi::generate(request.pool, file, &options.pyi);
            output.add(names::file_name(request.pool, file, ".pyi"), text);
        }
        let text = module::generate(request.pool, file)?;
        output.add(names::file_name(request.pool, file, ".py"), text);
        Ok(())
    })
}

/// Generates `_pb2.pyi` files with type hints.
pub fn generate_pyi(request: &Request) -> Result<CodeGeneratorResponse, String> {
    generate_each(request, |file, output| {
        let options = pyi::Options::parse(request.parameter)?;
        let text = pyi::generate(request.pool, file, &options);
        let default_name = || names::file_name(request.pool, file, ".pyi");
        output.add(options.file_name.unwrap_or_else(default_name), text);
        Ok(())
    })
}
