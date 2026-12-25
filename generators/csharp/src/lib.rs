//! Generates C# code, byte for byte like `protoc`.

mod defaults;
mod doc_comment;
mod enums;
mod field;
mod map_field;
mod message;
mod message_field;
mod names;
mod primitive_field;
mod reflection_class;
mod repeated_field;
mod wrapper_field;

use protoc_rs_analyzer::pool::{DescriptorPool, Element, FileId};
use protoc_rs_generator::{generate_each, parse_parameter, LanguageFeatures, Request};
use protoc_rs_schema::plugin::CodeGeneratorResponse;

/// Number of `pb.CSharpFeatures.nullable_reference_types`.
const NULLABLE_REFERENCE_TYPES: u32 = 1;

/// Characters of a namespace that could smuggle code into the output.
const BANNED_NAMESPACE_CHARACTERS: &str = ";{}()'\"`$#=<>|&[]/\\@\n\r!?*~^%,\0";

const CODE_ATTRIBUTES: &str = "[global::System.Diagnostics.DebuggerNonUserCodeAttribute]
[global::System.CodeDom.Compiler.GeneratedCode(\"protoc\", null)]
";
const OBSOLETE_ATTRIBUTE: &str = "[global::System.ObsoleteAttribute]\n";

struct Options {
    file_extension: String,
    /// Creates a directory for every part of a namespace that comes after
    /// this one.
    base_namespace: Option<String>,
    internal_access: bool,
    serializable: bool,
    strip_nonfunctional_codegen: bool,
}

impl Options {
    fn parse(parameter: &str) -> Result<Self, String> {
        let mut options = Self {
            file_extension: ".cs".to_string(),
            base_namespace: None,
            internal_access: false,
            serializable: false,
            strip_nonfunctional_codegen: false,
        };
        for (key, value) in parse_parameter(parameter) {
            match key.as_str() {
                "file_extension" => options.file_extension = value,
                "base_namespace" => options.base_namespace = Some(value),
                "internal_access" => options.internal_access = true,
                "serializable" => options.serializable = true,
                "experimental_strip_nonfunctional_codegen" => {
                    options.strip_nonfunctional_codegen = true;
                }
                _ => return Err(format!("Unknown generator option: {key}")),
            }
        }
        Ok(options)
    }
}

/// What all parts of a generated file need.
#[derive(Clone, Copy)]
struct Context<'a> {
    pool: &'a DescriptorPool,
    file: FileId,
    options: &'a Options,
    is_nullable_enabled: bool,
}

impl Context<'_> {
    fn access_level(&self) -> &'static str {
        if self.options.internal_access {
            "internal"
        } else {
            "public"
        }
    }

    /// Marks reference types that can be null.
    fn nullable_annotation(&self) -> &'static str {
        if self.is_nullable_enabled {
            "?"
        } else {
            ""
        }
    }
}

fn check_namespace(namespace: &str) -> Result<(), String> {
    let mut characters = namespace.chars();
    match characters.find(|c| BANNED_NAMESPACE_CHARACTERS.contains(*c)) {
        Some(c) => Err(format!(
            "Invalid character in csharp_namespace option: character '{c}' is not allowed because \
             it could enable code injection."
        )),
        None => Ok(()),
    }
}

pub fn generate(request: &Request) -> Result<CodeGeneratorResponse, String> {
    let pool = request.pool;
    let features = LanguageFeatures::new("pb.csharp");
    generate_each(request, |file, output| {
        let options = Options::parse(request.parameter)?;
        let file_options = pool[file].settings.options.as_ref();
        if let Some(namespace) = file_options.and_then(|o| o.csharp_namespace.as_deref()) {
            check_namespace(namespace)?;
        }
        field::check_wrapper_types(pool, file)?;
        let name = names::output_file(pool, file, &options)?;
        let element = Element::File(file);
        let context = Context {
            pool,
            file,
            options: &options,
            is_nullable_enabled: features.get(pool, file, element, NULLABLE_REFERENCE_TYPES) != 0,
        };
        output.add(name, reflection_class::generate(context));
        Ok(())
    })
}
