//! The code generators that run inside this program.

use crate::analyzer::pool::FileId;
use crate::analyzer::problem::{FileDatabase, Problem};
use crate::analyzer::{features, BuildConfig, PoolBuilder, Severity};
use crate::codegen;
use crate::feature_extensions::FeatureExtensions;
use crate::generator::{BuiltInGenerator, Generate, Request};
use crate::languages;
use crate::schema::plugin::{
    CodeGeneratorRequest, CodeGeneratorResponse, GeneratedFile, FEATURE_PROTO3_OPTIONAL,
    FEATURE_SUPPORTS_EDITIONS,
};
use crate::schema::{Edition, FileDescriptorProto, FileDescriptorSet};
use std::borrow::Cow;
use std::collections::BTreeMap;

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
    /// A generator that `protoc` does not have.
    Additional(codegen::Generate),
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

fn built_in<F>(
    built_in: &BuiltInGenerator<F>,
    maximum_edition: Edition,
    backend: Backend,
) -> Generator {
    let supported_features = if built_in.supports_editions {
        FEATURE_PROTO3_OPTIONAL | FEATURE_SUPPORTS_EDITIONS
    } else {
        FEATURE_PROTO3_OPTIONAL
    };
    Generator {
        flag: built_in.flag.into(),
        option_flag: built_in.option_flag.map(Cow::from),
        help: built_in.help.into(),
        supported_features,
        minimum_edition: features::MINIMUM_EDITION,
        maximum_edition,
        features: None,
        backend,
    }
}

/// All generators of this program, sorted by flag.
pub(crate) fn built_in_generators() -> Vec<Generator> {
    let official = languages::GENERATORS.iter().map(|generator| {
        let backend = Backend::Official(generator.generate);
        built_in(generator, features::MAXIMUM_EDITION, backend)
    });
    let additional = codegen::GENERATORS.iter().map(|generator| {
        let backend = Backend::Additional(generator.generate);
        built_in(generator, codegen::MAXIMUM_EDITION, backend)
    });
    let mut generators: Vec<Generator> = official.chain(additional).collect();
    generators.sort_by(|a, b| a.flag.cmp(&b.flag));
    generators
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

    /// Generates code for a request like the one that plugins get.
    pub(crate) fn generate(
        &self,
        request: CodeGeneratorRequest,
    ) -> Result<CodeGeneratorResponse, String> {
        match &self.backend {
            Backend::Official(generate) => generate_official(*generate, request),
            Backend::Additional(generate) => generate_additional(*generate, request),
            Backend::Custom(generate) => generate(with_source_options(request)),
        }
    }
}

fn generate_official(
    generate: Generate,
    request: CodeGeneratorRequest,
) -> Result<CodeGeneratorResponse, String> {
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
    generate(&Request {
        pool: &pool,
        files: &files,
        parameter: &request.parameter.unwrap_or_default(),
    })
}

fn generate_additional(
    generate: codegen::Generate,
    request: CodeGeneratorRequest,
) -> Result<CodeGeneratorResponse, String> {
    let parameters = request.parameter.unwrap_or_default();
    let mut parameters = parameters.split(',');
    if let Some(parameter) = parameters.find(|parameter| !parameter.is_empty()) {
        return Err(format!("Unknown generator option: {parameter}"));
    }
    let generated = generate(&FileDescriptorSet {
        file: request.proto_file,
        ..Default::default()
    });
    let generated = generated.map_err(|error| error.to_string())?;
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
