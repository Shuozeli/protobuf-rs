//! The descriptor of a file as code.

use crate::analyzer::pool::{DescriptorPool, FileId};
use crate::analyzer::strip_source_retention_options;
use crate::generator::number_format::c_escape;
use crate::generator::Printer;
use crate::schema::DescriptorMessage;

use crate::languages::java::context::Context;
use crate::languages::java::template::Template;

const BYTES_PER_LINE: usize = 40;
/// A string constant may not be longer than 64 KB.
const LINES_PER_STRING: usize = 400;

/// The encoded descriptor without what is only for the source.
pub fn descriptor_bytes(pool: &DescriptorPool, file: FileId) -> Vec<u8> {
    let mut proto = pool.file_proto(file);
    strip_source_retention_options(pool, &mut proto);
    proto.to_bytes()
}

/// Whether the descriptor of a dependency is taken from its class
/// `InternalDescriptors`. The classes for other files may come from versions
/// of `protoc` that did not have it.
fn has_internal_descriptors(file_name: &str) -> bool {
    matches!(
        file_name,
        "google/protobuf/descriptor.proto" | "google/protobuf/java_features.proto"
    )
}

/// Writes the code that sets the variable `descriptor`.
pub fn write_descriptor(cx: &Context, p: &mut Printer) {
    let bytes = if cx.options.strip_nonfunctional_codegen {
        Vec::new()
    } else {
        descriptor_bytes(cx.pool, cx.file)
    };
    p.write("java.lang.String[] descriptorData = {\n");
    p.with_indent(|p| {
        for (i, line) in bytes.chunks(BYTES_PER_LINE).enumerate() {
            if i > 0 && i % LINES_PER_STRING == 0 {
                p.write(",\n");
            } else if i > 0 {
                p.write(" +\n");
            }
            p.write_with(&[("data", &c_escape(line))], "\"$data$\"");
        }
    });
    p.write("\n};\n");
    p.write(
        r"
            descriptor = com.google.protobuf.Descriptors.FileDescriptor
              .internalBuildGeneratedFileFrom(descriptorData,
                new com.google.protobuf.Descriptors.FileDescriptor[] {
        ",
    );
    for file in &cx.pool[cx.file].dependencies {
        let class = cx.classes.file(*file);
        let template = if has_internal_descriptors(&cx.pool[*file].name) {
            "      $dependency$.InternalDescriptors.descriptor,\n"
        } else {
            "      $dependency$.getDescriptor(),\n"
        };
        p.write_with(&[("dependency", &class)], template);
    }
    p.write("    });\n");
}
