//! Language features of generators that do not come with this program.

use protoc_rs_analyzer::features::{self, MAXIMUM_EDITION, MINIMUM_EDITION};
use protoc_rs_analyzer::problem::{FileDatabase, Problem};
use protoc_rs_analyzer::{BuildConfig, PoolBuilder};
use protoc_rs_schema::{FeatureSetDefaults, FileDescriptorProto};

/// Extensions of `google.protobuf.FeatureSet`.
#[derive(Debug, Clone, Default)]
pub struct FeatureExtensions {
    /// The files that declare the extensions and everything they import.
    pub files: Vec<FileDescriptorProto>,
    /// Full names. `None` for one that the generator failed to find.
    pub names: Vec<Option<String>>,
}

struct Files {
    files: Vec<FileDescriptorProto>,
    errors: Vec<String>,
}

impl FileDatabase for Files {
    fn find_file(&mut self, name: &str, _report_missing: bool) -> Option<FileDescriptorProto> {
        let mut files = self.files.iter();
        files
            .find(|file| file.name.as_deref() == Some(name))
            .cloned()
    }

    fn report(&mut self, problem: Problem) {
        self.errors
            .push(format!("{}: {}", problem.file, problem.message));
    }
}

/// Defaults of the core features and of those of the named generators.
pub(crate) fn compile_feature_defaults<'a>(
    generators: impl Iterator<Item = (&'a str, &'a FeatureExtensions)>,
) -> Result<FeatureSetDefaults, String> {
    let mut database = Files {
        files: Vec::new(),
        errors: Vec::new(),
    };
    let mut extensions = Vec::new();
    for (generator, features) in generators {
        for name in &features.names {
            extensions.push(name.as_ref().ok_or_else(|| {
                format!("Built-in generator {generator} specifies an unknown feature extension.")
            })?);
        }
        database.files.extend(features.files.iter().cloned());
    }
    let names: Vec<String> = database
        .files
        .iter()
        .filter_map(|file| file.name.clone())
        .collect();
    let mut builder = PoolBuilder::new(&mut database, BuildConfig::for_generators());
    for name in names {
        builder.find_file(&name);
    }
    let pool = builder.into_pool();
    if !database.errors.is_empty() {
        return Err(database.errors.join("\n"));
    }
    let find = |name: &String| {
        let found = pool.find_extension(name);
        found.ok_or_else(|| format!("Unknown feature extension {name}."))
    };
    let extensions = extensions
        .into_iter()
        .map(find)
        .collect::<Result<Vec<_>, _>>()?;
    features::compile_defaults(&pool, &extensions, MINIMUM_EDITION, MAXIMUM_EDITION)
}
