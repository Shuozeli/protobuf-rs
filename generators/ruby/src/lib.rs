//! Generates Ruby code, byte for byte like `protoc`.

mod names;
mod rbs;
mod ruby;

use protoc_rs_generator::{generate_each, Request};
use protoc_rs_schema::plugin::CodeGeneratorResponse;

/// Generates `_pb.rb` files. There are no options, and unknown ones are
/// ignored.
pub fn generate(request: &Request) -> Result<CodeGeneratorResponse, String> {
    generate_each(request, |file, output| {
        let node = &request.pool[file];
        names::check_ruby_package(node)?;
        let name = names::require_name(&node.name) + ".rb";
        output.add(name, ruby::generate(request.pool, file));
        Ok(())
    })
}

/// Generates `_pb.rbs` files with type signatures.
pub fn generate_rbs(request: &Request) -> Result<CodeGeneratorResponse, String> {
    generate_each(request, |file, output| {
        let node = &request.pool[file];
        names::check_ruby_package(node)?;
        let name = names::require_name(&node.name) + ".rbs";
        output.add(name, rbs::generate(request.pool, node));
        Ok(())
    })
}
