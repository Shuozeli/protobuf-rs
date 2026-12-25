//! The code generators that run inside this program.

use crate::feature_extensions::FeatureExtensions;
use protoc_rs_analyzer::pool::FileId;
use protoc_rs_analyzer::problem::{FileDatabase, Problem};
use protoc_rs_analyzer::{features, BuildConfig, PoolBuilder, Severity};
use protoc_rs_codegen::{CodeGenError, RuntimeCodeGenOptions};
use protoc_rs_generator::{Generate, Request};
use protoc_rs_schema::plugin::{
    CodeGeneratorRequest, CodeGeneratorResponse, GeneratedFile, FEATURE_PROTO3_OPTIONAL,
    FEATURE_SUPPORTS_EDITIONS,
};
use protoc_rs_schema::{Edition, FileDescriptorProto, FileDescriptorSet};
use std::borrow::Cow;
use std::collections::BTreeMap;

/// Newest edition the generators that `protoc` does not have know.
const MAXIMUM_EDITION: Edition = Edition::V2024;

/// Generates code for a request like the one that plugins get.
pub type GenerateCustom =
    Box<dyn Fn(CodeGeneratorRequest) -> Result<CodeGeneratorResponse, String>>;

/// A code generator that is added to a [`Program`](crate::Program).
pub struct CustomGenerator {
    /// Such as `--foo_out`.
    pub flag: String,
    /// Flag for parameters, such as `--foo_opt`.
    pub option_flag: Option<String>,
    pub help: String,
    /// Bits as in `CodeGeneratorResponse.supported_features`.
    pub supported_features: u64,
    pub minimum_edition: Edition,
    pub maximum_edition: Edition,
    pub features: FeatureExtensions,
    /// All files of the request have the options that are only for source
    /// files.
    pub generate: GenerateCustom,
}

pub(crate) enum Backend {
    /// A generator that `protoc` has too.
    Official(Generate),
    Prost,
    Runtime,
    TypeScript,
    PythonDataclass,
    Custom(GenerateCustom),
}

pub(crate) struct Generator {
    pub(crate) flag: Cow<'static, str>,
    /// Flag for parameters.
    pub(crate) option_flag: Option<Cow<'static, str>>,
    pub(crate) help: Cow<'static, str>,
    pub(crate) supported_features: u64,
    pub(crate) minimum_edition: Edition,
    pub(crate) maximum_edition: Edition,
    /// `None` for generators of this program: their features are known.
    pub(crate) features: Option<FeatureExtensions>,
    pub(crate) backend: Backend,
}

impl From<CustomGenerator> for Generator {
    fn from(custom: CustomGenerator) -> Self {
        Self {
            flag: custom.flag.into(),
            option_flag: custom.option_flag.map(Cow::from),
            help: custom.help.into(),
            supported_features: custom.supported_features,
            minimum_edition: custom.minimum_edition,
            maximum_edition: custom.maximum_edition,
            features: Some(custom.features),
            backend: Backend::Custom(custom.generate),
        }
    }
}

fn generator(
    flag: &'static str,
    option_flag: &'static str,
    help: &'static str,
    backend: Backend,
) -> Generator {
    let maximum_edition = match backend {
        Backend::Official(_) => features::MAXIMUM_EDITION,
        _ => MAXIMUM_EDITION,
    };
    Generator {
        flag: flag.into(),
        option_flag: Some(option_flag.into()),
        help: help.into(),
        supported_features: FEATURE_PROTO3_OPTIONAL | FEATURE_SUPPORTS_EDITIONS,
        minimum_edition: features::MINIMUM_EDITION,
        maximum_edition,
        features: None,
        backend,
    }
}

/// All generators of this program, sorted by flag.
pub(crate) fn built_in_generators() -> Vec<Generator> {
    vec![
        generator(
            "--cpp_out",
            "--cpp_opt",
            "Generate C++ header and source.",
            Backend::Official(protoc_rs_cpp_generator::generate),
        ),
        generator(
            "--csharp_out",
            "--csharp_opt",
            "Generate C# source file.",
            Backend::Official(protoc_rs_csharp_generator::generate),
        ),
        generator(
            "--dataclass_out",
            "--dataclass_opt",
            "Generate Python dataclasses.",
            Backend::PythonDataclass,
        ),
        generator(
            "--java_out",
            "--java_opt",
            "Generate Java source file.",
            Backend::Official(protoc_rs_java_generator::generate),
        ),
        generator(
            "--kotlin_out",
            "--kotlin_opt",
            "Generate Kotlin file.",
            Backend::Official(protoc_rs_kotlin_generator::generate),
        ),
        generator(
            "--nodejs_out",
            "--nodejs_opt",
            "Same as --ts_out.",
            Backend::TypeScript,
        ),
        generator(
            "--objc_out",
            "--objc_opt",
            "Generate Objective-C header and source.",
            Backend::Official(protoc_rs_objc_generator::generate),
        ),
        generator(
            "--php_out",
            "--php_opt",
            "Generate PHP source file.",
            Backend::Official(protoc_rs_php_generator::generate),
        ),
        generator(
            "--prost_out",
            "--prost_opt",
            "Generate Rust types for prost.",
            Backend::Prost,
        ),
        Generator {
            option_flag: None,
            ..generator(
                "--pyi_out",
                "",
                "Generate python pyi stub.",
                Backend::Official(protoc_rs_python_generator::generate_pyi),
            )
        },
        generator(
            "--python_out",
            "--python_opt",
            "Generate Python source file.",
            Backend::Official(protoc_rs_python_generator::generate),
        ),
        Generator {
            supported_features: FEATURE_PROTO3_OPTIONAL,
            ..generator(
                "--rbs_out",
                "--rbs_opt",
                "Generate RBS type definition.",
                Backend::Official(protoc_rs_ruby_generator::generate_rbs),
            )
        },
        generator(
            "--ruby_out",
            "--ruby_opt",
            "Generate Ruby source file.",
            Backend::Official(protoc_rs_ruby_generator::generate),
        ),
        generator(
            "--runtime_out",
            "--runtime_opt",
            "Generate Rust for protoc-rs-runtime.",
            Backend::Runtime,
        ),
        generator(
            "--rust_out",
            "--rust_opt",
            "Generate Rust sources.",
            Backend::Official(protoc_rs_rust_generator::generate),
        ),
        generator(
            "--ts_out",
            "--ts_opt",
            "Generate TypeScript interfaces.",
            Backend::TypeScript,
        ),
    ]
}

/// The files of a request. They have been checked before.
struct RequestFiles {
    files: Vec<FileDescriptorProto>,
    errors: Vec<String>,
}

impl FileDatabase for RequestFiles {
    fn find_file(&mut self, name: &str, _report_missing: bool) -> Option<FileDescriptorProto> {
        let mut files = self.files.iter();
        files
            .find(|file| file.name.as_deref() == Some(name))
            .cloned()
    }

    fn report(&mut self, problem: Problem) {
        if problem.severity == Severity::Error {
            self.errors
                .push(format!("{}: {}", problem.file, problem.message));
        }
    }
}

/// Replaces the files to generate code for by those with all options.
fn with_source_options(mut request: CodeGeneratorRequest) -> CodeGeneratorRequest {
    for source in &request.source_file_descriptors {
        let mut files = request.proto_file.iter_mut();
        if let Some(file) = files.find(|file| file.name == source.name) {
            file.clone_from(source);
        }
    }
    request
}

impl Generator {
    /// Whether a plugin with the same flag is used instead.
    pub(crate) fn is_replaceable(&self) -> bool {
        !matches!(self.backend, Backend::Official(_) | Backend::Custom(_))
    }

    fn check_parameters(&self, parameters: &str) -> Result<RuntimeCodeGenOptions, String> {
        let mut options = RuntimeCodeGenOptions::default();
        for parameter in parameters
            .split(',')
            .filter(|parameter| !parameter.is_empty())
        {
            let (name, value) = match parameter.split_once('=') {
                Some((name, value)) => (name, Some(value)),
                None => (parameter, None),
            };
            match (&self.backend, name) {
                (Backend::Runtime, "json") => {
                    options.json = true;
                    options.json_feature = value.map(str::to_string);
                }
                _ => return Err(format!("Unknown generator option: {parameter}")),
            }
        }
        Ok(options)
    }

    /// Generates code for a request like the one that plugins get.
    pub(crate) fn generate(
        &self,
        request: CodeGeneratorRequest,
    ) -> Result<CodeGeneratorResponse, String> {
        if let Backend::Custom(generate) = &self.backend {
            return generate(with_source_options(request));
        }
        let parameters = request.parameter.unwrap_or_default();
        if let Backend::Official(generate) = self.backend {
            let mut database = RequestFiles {
                files: request.proto_file,
                errors: Vec::new(),
            };
            let mut builder = PoolBuilder::new(&mut database, BuildConfig::for_generators());
            let names = request.file_to_generate.iter();
            let files: Option<Vec<FileId>> = names.map(|name| builder.find_file(name)).collect();
            let pool = builder.into_pool();
            let Some(files) = files else {
                return Err(database.errors.join("\n"));
            };
            return generate(&Request {
                pool: &pool,
                files: &files,
                parameter: &parameters,
            });
        }
        let files = FileDescriptorSet {
            file: request.proto_file,
            ..Default::default()
        };
        let files = &files;
        let parameters = parameters.as_str();
        let options = self.check_parameters(parameters)?;
        let generated = match self.backend {
            Backend::Prost => protoc_rs_codegen::generate_rust(files),
            Backend::Runtime => {
                protoc_rs_codegen::generate_rust_runtime_with_options(files, &options)
            }
            Backend::TypeScript => protoc_rs_codegen::generate_typescript(files),
            Backend::PythonDataclass | Backend::Official(_) | Backend::Custom(_) => {
                protoc_rs_codegen::generate_python(files)
            }
        };
        let generated = generated.map_err(|error: CodeGenError| error.to_string())?;
        let sorted: BTreeMap<String, String> = generated.into_iter().collect();
        let file = sorted.into_iter().map(|(name, content)| GeneratedFile {
            name: Some(name),
            content: Some(content.into_bytes()),
            ..Default::default()
        });
        Ok(CodeGeneratorResponse {
            file: file.collect(),
            ..Default::default()
        })
    }
}

/// Runs a generator of this program, given by its flag such as `--cpp_out`.
pub fn generate(
    flag: &str,
    request: CodeGeneratorRequest,
) -> Result<CodeGeneratorResponse, String> {
    let generators = built_in_generators();
    let mut generators = generators.iter();
    let generator = generators.find(|generator| generator.flag == flag);
    generator
        .ok_or_else(|| format!("There is no generator for {flag}."))?
        .generate(request)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn generators_are_sorted_for_the_help_text() {
        // Arrange
        let generators = built_in_generators();

        // Act
        let is_sorted = generators.is_sorted_by_key(|generator| generator.flag.clone());

        // Assert
        assert!(is_sorted);
    }
}
