//! Generates C++ code, byte for byte like `protoc`.

mod context;
mod debug_string;
mod enum_data;
mod enum_type;
mod extension;
mod field_layout;
mod field_traits;
mod fields;
mod file;
mod file_traits;
mod forward_declarations;
mod includes;
mod message;
mod names;
mod namespace;
mod optimize_mode;
mod options;
mod parse_function;
mod parse_table;
mod reflection;
mod scc;
mod service;
mod source;
mod tracker;
mod utf8_check;
mod validation;
mod variable;

use protoc_rs_analyzer::pool::FileId;
use protoc_rs_generator::{generate_each, strip_proto, to_base64, Output, Printer, Request};
use protoc_rs_schema::plugin::CodeGeneratorResponse;
use protoc_rs_schema::DescriptorMessage;

use context::Context;
use file::FileGenerator;
use options::Options;
use variable::{variable, Variable};

/// Short names for what almost all templates use.
fn common_variables() -> Vec<Variable> {
    vec![
        variable("pb", "::google::protobuf"),
        variable("pbi", "::google::protobuf::internal"),
        variable("string", "std::string"),
        variable("int8", "::int8_t"),
        variable("int32", "::int32_t"),
        variable("int64", "::int64_t"),
        variable("uint8", "::uint8_t"),
        variable("uint32", "::uint32_t"),
        variable("uint64", "::uint64_t"),
        variable("hrule_thick", format!("// {}\n", "=".repeat(67))),
        variable("hrule_thin", format!("// {}\n", "-".repeat(67))),
        variable("nullable", "PROTOBUF_NULLABLE"),
        variable("nonnull", "PROTOBUF_NONNULL"),
        variable("GOOGLE_PROTOBUF", "GOOGLE_PROTOBUF"),
        variable("CHK", "ABSL_CHECK"),
        variable("DCHK", "ABSL_DCHECK"),
    ]
}

fn generate_file(context: &Context, file: FileId, output: &mut Output) -> Result<(), String> {
    context.validate_fields(file)?;
    context.validate_namespace(file)?;
    let generator = FileGenerator::new(context, file);
    let common = common_variables();
    let variables = generator.variables();
    let write = |write: &dyn Fn(&mut Printer)| {
        let mut p = Printer::new();
        variable::with(&mut p, &common, |p| variable::with(p, &variables, write));
        p.into_annotated()
    };
    let add_header = |output: &mut Output, name: String, write_header: &dyn Fn(&mut Printer)| {
        let (mut text, annotations) = write(write_header);
        let info_name = format!("{name}.meta");
        let options = &context.options;
        if options.annotate_headers && options.inline_annotations {
            let info = to_base64(&annotations.to_bytes());
            text.push_str(&format!("// {info_name} {info}\n"));
        }
        output.add(name, text);
        if options.annotate_headers && !options.inline_annotations {
            output.add(info_name, annotations.to_bytes());
        }
    };

    let name = strip_proto(&context.pool[file].name);
    if context.options.proto_header {
        add_header(output, format!("{name}.proto.h"), &|p| {
            generator.write_proto_header(p);
        });
    }
    add_header(output, format!("{name}.pb.h"), &|p| {
        generator.write_message_header(p);
    });
    let write_source = |write_code: &dyn Fn(&mut Printer)| write(write_code).0;
    if !context.uses_implicit_weak_fields(file) {
        let text = write_source(&|p| generator.write_source(p));
        output.add(format!("{name}.pb.cc"), text);
        return Ok(());
    }

    // One file for each message and extension, so that the linker can leave
    // out those that are not used.
    let text = write_source(&|p| generator.write_global_source(p));
    output.add(format!("{name}.pb.cc"), text);
    let messages = (0..generator.messages.len())
        .map(|index| write_source(&|p| generator.write_message_source(index, p)));
    let extensions = (0..generator.extensions.len())
        .map(|index| write_source(&|p| generator.write_extension_source(index, p)));
    let mut sources: Vec<String> = messages.chain(extensions).collect();
    let count = context.options.source_file_count;
    if count != 0 && sources.len() > count {
        return Err(
            "There must be at least as many numbered .cc files as messages and extensions."
                .to_string(),
        );
    }
    sources.resize(sources.len().max(count), String::new());
    for (index, source) in sources.into_iter().enumerate() {
        output.add(format!("{name}.out/{index}.cc"), source);
    }
    Ok(())
}

pub fn generate(request: &Request) -> Result<CodeGeneratorResponse, String> {
    let options = Options::parse(request.parameter)?;
    let mut context = Context::new(request.pool, options);
    generate_each(request, |file, output| {
        context.select_file(file);
        generate_file(&context, file, output)
    })
}
