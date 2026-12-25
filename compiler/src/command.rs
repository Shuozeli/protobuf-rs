//! What one run of the program does.

use protoc_rs_analyzer::pool::{DescriptorPool, FileId, Symbol};
use protoc_rs_analyzer::problem::FileDatabase;
use protoc_rs_analyzer::{
    features, strip_source_retention_options, BuildConfig, ExtensionDeclarations, PoolBuilder,
    Severity, SourceDatabase, TransitiveFiles,
};
use protoc_rs_schema::plugin::{CodeGeneratorRequest, FEATURE_SUPPORTS_EDITIONS};
use protoc_rs_schema::*;
use std::collections::HashSet;

use crate::arguments::{AllowedImports, Arguments, Mode, OutputDirective};
use crate::checks::{self, GeneratorSupport};
use crate::descriptor_sets::DescriptorSets;
use crate::error_printer::ErrorPrinter;
use crate::feature_extensions::compile_feature_defaults;
use crate::files::write_file;
use crate::generators::Generator;
use crate::output::{is_archive, OutputFiles};
use crate::plugin::PluginCommand;
use crate::source_tree::{installed_proto_path, SourceTree};
use crate::{compiler_version, encoding, free_numbers, Failed};

/// Plugins that replaced a built-in generator and do not expect JSON names.
const PLUGINS_WITHOUT_JSON_NAMES: [&str; 4] = [
    "protoc-gen-cpp",
    "protoc-gen-java",
    "protoc-gen-mutable_java",
    "protoc-gen-python",
];

/// Which parts of a file go into a descriptor set.
#[derive(Clone, Copy)]
struct Contents {
    json_names: bool,
    source_info: bool,
    source_options: bool,
}

impl Contents {
    fn describe(self, pool: &DescriptorPool, file: FileId) -> FileDescriptorProto {
        let mut proto = pool.file_proto(file);
        if self.source_info {
            proto.source_code_info = pool[file].source_code_info.clone();
        }
        if !self.source_options {
            strip_source_retention_options(pool, &mut proto);
        }
        if self.json_names {
            pool.add_json_names(file, &mut proto);
        }
        proto
    }
}

pub(crate) struct Command<'p> {
    pub(crate) arguments: Arguments<'p>,
}

impl Command<'_> {
    pub(crate) fn run(mut self) -> Result<(), Failed> {
        if self.arguments.mode == Mode::DecodeRaw {
            return encoding::decode_raw();
        }
        let mut sets = DescriptorSets::read(&self.arguments.descriptor_set_in)?;
        if self.arguments.proto_path.is_empty() {
            self.check_inputs_in_sets(&sets)?;
            let printer = ErrorPrinter::new(self.arguments.error_format, None);
            sets.set_printer(&printer);
            return self.compile(&mut sets, &printer, None);
        }
        let mut tree = SourceTree::default();
        if self.arguments.program.has_common_files {
            tree.add_common_files();
        }
        for (virtual_path, disk_path) in &self.arguments.proto_path {
            tree.map_path(virtual_path, disk_path);
        }
        if let Some(path) = installed_proto_path() {
            tree.map_path("", &path);
        }
        self.make_inputs_relative(&tree, &sets)?;
        let printer = ErrorPrinter::new(self.arguments.error_format, Some(&tree));
        let mut database = SourceDatabase::new(&tree, &printer, Some(&mut sets));
        self.compile(&mut database, &printer, Some(&tree))
    }

    fn check_inputs_in_sets(&self, sets: &DescriptorSets) -> Result<(), Failed> {
        for input in &self.arguments.input_files {
            let Some(file) = sets.find(input) else {
                eprintln!(
                    "Could not find file in descriptor database: {input}: No such file or \
                     directory"
                );
                return Err(Failed);
            };
            self.check_services(input, file.service.len())?;
        }
        Ok(())
    }

    fn check_services(&self, file: &str, count: usize) -> Result<(), Failed> {
        if self.arguments.disallow_services && count > 0 {
            eprintln!("{file}: This file contains services, but --disallow_services was used.");
            return Err(Failed);
        }
        Ok(())
    }

    fn make_inputs_relative(
        &mut self,
        tree: &SourceTree,
        sets: &DescriptorSets,
    ) -> Result<(), Failed> {
        let is_known = |name: &str| sets.find(name).is_some();
        for input in &mut self.arguments.input_files {
            *input = tree.make_relative(input, is_known)?;
        }
        if let Some(allowed) = &mut self.arguments.allowed_public_imports {
            let mut names = HashSet::new();
            for name in allowed.iter() {
                names.insert(tree.make_relative(name, is_known)?);
            }
            names.extend(self.arguments.input_files.iter().cloned());
            *allowed = names;
        }
        Ok(())
    }

    fn compile(
        &self,
        database: &mut dyn FileDatabase,
        printer: &ErrorPrinter,
        tree: Option<&SourceTree>,
    ) -> Result<(), Failed> {
        let arguments = &self.arguments;
        let declarations = if arguments.mode == Mode::Compile {
            ExtensionDeclarations::CheckCustom
        } else {
            ExtensionDeclarations::Ignore
        };
        let config = BuildConfig::new(declarations);
        let mut builder = PoolBuilder::new(database, config);
        if let Some(defaults) = self.feature_defaults()? {
            builder.set_feature_defaults(defaults);
        }
        let files = self.build_inputs(&mut builder)?;
        let pool = builder.pool();
        let is_ok = checks::check_files(pool, &files, printer);
        if let Some(allowed) = &arguments.allowed_public_imports {
            checks::warn_about_public_imports(pool, &files, allowed);
        }
        if !is_ok || !(arguments.experimental_editions || checks::check_editions(pool, &files)) {
            return Err(Failed);
        }

        let mut outputs = self.generate(pool, &files)?;
        for (location, output) in &mut outputs {
            let allow_escape = arguments.unsafe_allow_out_dir_escape;
            match is_archive(location) {
                true => output.write_to_archive(location, allow_escape)?,
                false => output.write_to_directory(location, allow_escape)?,
            }
        }
        if let (Some(name), Some(tree)) = (&arguments.dependency_out, tree) {
            self.write_dependencies(name, pool, &files, &outputs, tree)?;
        }
        if let Some(name) = &arguments.descriptor_set_out {
            write_file(name, &self.descriptor_set(pool, &files).to_bytes())?;
        }
        if let Some(name) = &arguments.edition_defaults_out {
            self.write_edition_defaults(name, &mut builder)?;
        }
        let fatal_warnings = arguments.fatal_warnings;
        match &arguments.mode {
            Mode::Encode(type_name) => {
                let format = arguments.error_format;
                let is_deterministic = arguments.deterministic_output;
                encoding::encode(
                    &mut builder,
                    type_name,
                    format,
                    is_deterministic,
                    fatal_warnings,
                )?;
            }
            Mode::Decode(type_name) => {
                encoding::decode(&mut builder, type_name, fatal_warnings)?;
            }
            Mode::Compile | Mode::DecodeRaw | Mode::PrintFreeNumbers => {}
        }
        if printer.found_errors() || (fatal_warnings && printer.found_warnings()) {
            return Err(Failed);
        }
        if arguments.mode == Mode::PrintFreeNumbers {
            let pool = builder.pool();
            for message in files.iter().flat_map(|file| &pool[*file].messages) {
                for line in free_numbers::free_number_lines(pool, *message) {
                    println!("{line}");
                }
            }
        }
        Ok(())
    }

    /// Defaults of the features that the used generators have. `None` when all
    /// of them come with this program, which has these defaults.
    fn feature_defaults(&self) -> Result<Option<FeatureSetDefaults>, Failed> {
        let directives = self.arguments.output_directives.iter();
        let used: Vec<(&str, &Generator)> = directives
            .filter_map(|directive| Some((directive.name.as_str(), directive.generator?)))
            .collect();
        if used
            .iter()
            .all(|(_, generator)| generator.features.is_none())
        {
            return Ok(None);
        }
        for (name, generator) in &used {
            let supports_editions = generator.supported_features & FEATURE_SUPPORTS_EDITIONS != 0;
            if supports_editions && !self.arguments.experimental_editions {
                check_edition_range(name, generator)?;
            }
        }
        let features = used
            .iter()
            .filter_map(|(name, generator)| Some((*name, generator.features.as_ref()?)));
        let defaults = compile_feature_defaults(features);
        defaults.map(Some).map_err(|message| {
            eprintln!("{message}");
            Failed
        })
    }

    fn build_inputs(&self, builder: &mut PoolBuilder) -> Result<Vec<FileId>, Failed> {
        let arguments = &self.arguments;
        if !arguments.proto_path.is_empty() {
            for input in &arguments.input_files {
                builder.add_direct_input_file(input, Severity::Warning);
            }
        }
        let mut files = Vec::new();
        for input in &arguments.input_files {
            let id = builder.find_file(input).ok_or(Failed)?;
            files.push(id);
            let pool = builder.pool();
            let file = &pool[id];
            self.check_services(&file.name, file.services.len())?;
            let imports = file.dependencies.iter().map(|import| &pool[*import].name);
            check_imports(&arguments.direct_dependencies, &file.name, imports)?;
            let imports = file.option_dependencies.iter();
            check_imports(&arguments.option_dependencies, &file.name, imports)?;
        }
        Ok(files)
    }

    // Code generation.

    /// Runs all generators. Generators with the same output location can
    /// insert text into each other's files.
    fn generate(
        &self,
        pool: &DescriptorPool,
        files: &[FileId],
    ) -> Result<Vec<(String, OutputFiles)>, Failed> {
        let mut outputs: Vec<(String, OutputFiles)> = Vec::new();
        for directive in &self.arguments.output_directives {
            let mut location = directive.location.clone();
            if !is_archive(&location) && !location.is_empty() && !location.ends_with('/') {
                location.push('/');
            }
            let known = outputs.iter().position(|(other, _)| *other == location);
            let index = known.unwrap_or_else(|| {
                outputs.push((location, OutputFiles::default()));
                outputs.len() - 1
            });
            let output = &mut outputs[index].1;
            let result = match directive.generator {
                Some(generator) => self.run_generator(generator, directive, pool, files, output),
                None => self.run_plugin(directive, pool, files, output),
            };
            if let Err(message) = result {
                eprintln!("{}: {message}", directive.name);
                return Err(Failed);
            }
        }
        Ok(outputs)
    }

    fn run_generator(
        &self,
        generator: &Generator,
        directive: &OutputDirective,
        pool: &DescriptorPool,
        files: &[FileId],
        output: &mut OutputFiles,
    ) -> Result<(), String> {
        let options = self
            .arguments
            .generator_parameters
            .get(generator.flag.as_ref());
        let parameters = join_parameters(&directive.parameter, options);
        let support = GeneratorSupport {
            name: &directive.name,
            features: generator.supported_features,
            minimum_edition: generator.minimum_edition,
            maximum_edition: generator.maximum_edition,
        };
        if !support.check_proto3_optional(pool, files)
            || !(self.arguments.experimental_editions || support.check_editions(pool, files))
        {
            return Err(String::new());
        }
        let request = self.request(pool, files, &directive.name, parameters);
        let response = generator.generate(request)?;
        output.add_response(response, &directive.name)
    }

    fn run_plugin(
        &self,
        directive: &OutputDirective,
        pool: &DescriptorPool,
        files: &[FileId],
        output: &mut OutputFiles,
    ) -> Result<(), String> {
        let arguments = &self.arguments;
        let plugin = arguments.program.plugin_name(&directive.name);
        let options = arguments.plugin_parameters.get(&plugin);
        let parameters = join_parameters(&directive.parameter, options);
        let request = self.request(pool, files, &plugin, parameters);
        let command = PluginCommand {
            path: arguments.plugins.get(&plugin).cloned(),
            name: plugin.clone(),
            prefix: arguments
                .plugin_command_prefixes
                .get(&plugin)
                .cloned()
                .unwrap_or_default(),
        };
        let response = command
            .run(&request)
            .map_err(|message| format!("{plugin}: {message}"))?;
        let support = GeneratorSupport {
            name: &plugin,
            features: response.supported_features.unwrap_or(0),
            minimum_edition: response.minimum_edition.unwrap_or_default(),
            maximum_edition: response.maximum_edition.unwrap_or_default(),
        };
        let error = response.error.clone().unwrap_or_default();
        output.add_response(response, &plugin)?;
        let mut is_ok = support.check_proto3_optional(pool, files);
        is_ok &= arguments.experimental_editions || support.check_editions(pool, files);
        match is_ok && error.is_empty() {
            true => Ok(()),
            false => Err(error),
        }
    }

    fn request(
        &self,
        pool: &DescriptorPool,
        files: &[FileId],
        plugin: &str,
        parameters: String,
    ) -> CodeGeneratorRequest {
        let is_built_in = plugin.starts_with("--");
        let is_bootstrap = !is_built_in && parameters.split(',').any(|p| p == "bootstrap");
        let source = Contents {
            json_names: !is_built_in && !PLUGINS_WITHOUT_JSON_NAMES.contains(&plugin),
            source_info: true,
            source_options: true,
        };
        let runtime = Contents {
            json_names: source.json_names && !is_bootstrap,
            source_info: !is_bootstrap,
            source_options: false,
        };
        let mut all = TransitiveFiles::default();
        for file in files {
            all.add_option_imports(pool, *file);
            all.add(pool, *file);
        }
        let mut request = CodeGeneratorRequest {
            file_to_generate: files.iter().map(|file| pool[*file].name.clone()).collect(),
            parameter: Some(parameters).filter(|parameters| !parameters.is_empty()),
            compiler_version: Some(compiler_version()),
            ..Default::default()
        };
        for file in all.ordered {
            let contents = if files.contains(&file) {
                runtime
            } else {
                source
            };
            request.proto_file.push(contents.describe(pool, file));
            if files.contains(&file) {
                request
                    .source_file_descriptors
                    .push(source.describe(pool, file));
            }
        }
        request
    }

    // Other output.

    fn descriptor_set(&self, pool: &DescriptorPool, files: &[FileId]) -> FileDescriptorSet {
        let arguments = &self.arguments;
        let mut all = TransitiveFiles::default();
        if !arguments.include_imports {
            for file in files {
                let options = pool[*file].option_dependencies.iter();
                let options = options.filter_map(|name| pool.find_file(name));
                let imports = pool[*file].dependencies.iter().copied().chain(options);
                for import in imports.filter(|import| !files.contains(import)) {
                    all.skip(import);
                }
            }
        }
        for file in files {
            all.add_option_imports(pool, *file);
            all.add(pool, *file);
        }
        let contents = Contents {
            json_names: true,
            source_info: arguments.include_source_info,
            source_options: arguments.retain_options,
        };
        FileDescriptorSet {
            file: all
                .ordered
                .iter()
                .map(|file| contents.describe(pool, *file))
                .collect(),
            ..Default::default()
        }
    }

    /// Writes a makefile rule: all output files depend on all source files.
    fn write_dependencies(
        &self,
        name: &str,
        pool: &DescriptorPool,
        files: &[FileId],
        outputs: &[(String, OutputFiles)],
        tree: &SourceTree,
    ) -> Result<(), Failed> {
        let mut targets = Vec::new();
        for (location, output) in outputs {
            targets.extend(output.names().map(|name| {
                let path = format!("{location}{name}");
                path.strip_prefix("./").unwrap_or(&path).to_string()
            }));
        }
        targets.extend(self.arguments.descriptor_set_out.clone());
        targets.extend(self.arguments.edition_defaults_out.clone());
        if targets.is_empty() {
            return write_file(name, b"");
        }
        let mut all = TransitiveFiles::default();
        for file in files {
            all.add_option_imports(pool, *file);
            all.add(pool, *file);
        }
        // Files embedded in this program are not on disk and never change.
        let sources = all
            .ordered
            .iter()
            .filter_map(|file| tree.disk_file(&pool[*file].name).ok());
        let sources: Vec<String> = sources.collect();
        let rule = format!("{}: {}", targets.join(" \\\n"), sources.join("\\\n "));
        write_file(name, rule.as_bytes())
    }

    fn write_edition_defaults(&self, name: &str, builder: &mut PoolBuilder) -> Result<(), Failed> {
        let Some(Symbol::Message(feature_set)) = builder.find_symbol(FeatureSet::FULL_NAME) else {
            eprintln!(
                "{name}: Could not find FeatureSet in descriptor pool.  Please make sure \
                 descriptor.proto is in your import path"
            );
            return Err(Failed);
        };
        let pool = builder.pool();
        let extensions: Vec<_> = pool.extensions_of(feature_set).collect();
        let minimum = self.arguments.edition_defaults_minimum;
        let maximum = self.arguments.edition_defaults_maximum;
        let defaults = features::compile_defaults(
            pool,
            &extensions,
            minimum.unwrap_or(features::MINIMUM_EDITION),
            maximum.unwrap_or(features::MAXIMUM_EDITION),
        );
        match defaults {
            Ok(defaults) => write_file(name, &defaults.to_bytes()),
            Err(message) => {
                eprintln!("{name}: {message}");
                Err(Failed)
            }
        }
    }
}

/// All generators that support editions must agree on the oldest one.
fn check_edition_range(name: &str, generator: &Generator) -> Result<(), Failed> {
    let minimum = generator.minimum_edition;
    if minimum != features::MINIMUM_EDITION {
        eprintln!(
            "Built-in generator {name} specifies a minimum edition {minimum} which is not the \
             protoc minimum {}.",
            features::MINIMUM_EDITION
        );
        return Err(Failed);
    }
    let maximum = generator.maximum_edition;
    if maximum > features::MAXIMUM_EDITION {
        eprintln!(
            "Built-in generator {name} specifies a maximum edition {maximum} which is later than \
             the protoc maximum {}.",
            features::MAXIMUM_EDITION
        );
        return Err(Failed);
    }
    Ok(())
}

fn join_parameters(parameter: &str, options: Option<&String>) -> String {
    let parts = [parameter, options.map_or("", String::as_str)];
    let parts: Vec<&str> = parts.into_iter().filter(|part| !part.is_empty()).collect();
    parts.join(",")
}

fn check_imports<'a>(
    allowed: &AllowedImports,
    file: &str,
    imports: impl Iterator<Item = &'a String>,
) -> Result<(), Failed> {
    let Some(names) = &allowed.names else {
        return Ok(());
    };
    let mut result = Ok(());
    for import in imports.filter(|import| !names.contains(*import)) {
        eprintln!("{file}: {}", allowed.message.replace("%s", import));
        result = Err(Failed);
    }
    result
}
