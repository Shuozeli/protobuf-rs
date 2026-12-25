//! Generates Rust code, byte for byte like `protoc`.

mod accessors;
mod annotations;
mod context;
mod cpp_names;
mod entry_point;
mod enums;
mod extension;
mod file;
mod keywords;
mod message;
mod message_cycles;
mod mini_descriptor;
mod names;
mod oneof;
mod options;
mod runtime_limits;

use protoc_rs_generator::{generate_each, Request};
use protoc_rs_schema::plugin::CodeGeneratorResponse;

pub fn generate(request: &Request) -> Result<CodeGeneratorResponse, String> {
    generate_each(request, |file, output| {
        let options = options::Options::parse(request.parameter)?;
        let crate_names = options.read_crate_mapping()?;
        file::generate(request, &options, &crate_names, file, output)
    })
}
