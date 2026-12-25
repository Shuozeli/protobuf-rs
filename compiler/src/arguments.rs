//! Understands the command line.

use protoc_rs_schema::Edition;
use std::collections::{HashMap, HashSet};
use std::path::Path;

use crate::error_printer::ErrorFormat;
use crate::generators::Generator;
use crate::program::Program;
use crate::source_tree::{is_absolute_windows_path, is_absolute_windows_path_start};
use crate::{Failed, PROTOC_VERSION};

const PATH_SEPARATOR: char = if cfg!(windows) { ';' } else { ':' };
const HELP_OPTIONS: &str = include_str!("help_options.txt");
const HELP_ARGUMENT_FILE: &str = include_str!("help_argument_file.txt");
const NOTICES: &str = include_str!("../../LICENSE");

/// What to do with the compiled files.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub(crate) enum Mode {
    #[default]
    Compile,
    /// Encode a message of this type.
    Encode(String),
    Decode(String),
    DecodeRaw,
    PrintFreeNumbers,
}

/// One `--*_out` flag.
pub(crate) struct OutputDirective<'p> {
    /// The flag.
    pub(crate) name: String,
    /// `None` for plugins.
    pub(crate) generator: Option<&'p Generator>,
    pub(crate) parameter: String,
    pub(crate) location: String,
}

/// Imports that files may have, from `--direct_dependencies` or
/// `--option_dependencies`.
#[derive(Debug)]
pub(crate) struct AllowedImports {
    pub(crate) names: Option<HashSet<String>>,
    pub(crate) message: String,
}

impl AllowedImports {
    fn new(message: &str) -> Self {
        Self {
            names: None,
            message: message.to_string(),
        }
    }
}

pub(crate) struct Arguments<'p> {
    pub(crate) program: &'p Program,
    pub(crate) executable: String,
    pub(crate) mode: Mode,
    /// Virtual and disk path.
    pub(crate) proto_path: Vec<(String, String)>,
    pub(crate) input_files: Vec<String>,
    pub(crate) direct_dependencies: AllowedImports,
    pub(crate) option_dependencies: AllowedImports,
    pub(crate) allowed_public_imports: Option<HashSet<String>>,
    pub(crate) output_directives: Vec<OutputDirective<'p>>,
    /// Parameters from `--*_opt`, by the `--*_out` flag they belong to.
    pub(crate) generator_parameters: HashMap<&'p str, String>,
    /// Parameters from `--*_opt`, by plugin.
    pub(crate) plugin_parameters: HashMap<String, String>,
    /// Paths from `--plugin`.
    pub(crate) plugins: HashMap<String, String>,
    pub(crate) plugin_command_prefixes: HashMap<String, Vec<String>>,
    pub(crate) descriptor_set_in: Vec<String>,
    pub(crate) descriptor_set_out: Option<String>,
    pub(crate) dependency_out: Option<String>,
    pub(crate) edition_defaults_out: Option<String>,
    pub(crate) edition_defaults_minimum: Option<Edition>,
    pub(crate) edition_defaults_maximum: Option<Edition>,
    pub(crate) include_imports: bool,
    pub(crate) include_source_info: bool,
    pub(crate) retain_options: bool,
    pub(crate) disallow_services: bool,
    pub(crate) unsafe_allow_out_dir_escape: bool,
    pub(crate) deterministic_output: bool,
    pub(crate) experimental_editions: bool,
    pub(crate) fatal_warnings: bool,
    pub(crate) error_format: ErrorFormat,
}

/// Why the program ends before it compiles anything.
#[derive(Debug)]
pub(crate) enum Exit {
    /// It did what was asked, such as printing the version.
    Done,
    Failed,
}

impl From<Failed> for Exit {
    fn from(_: Failed) -> Self {
        Exit::Failed
    }
}

/// Prints a message and gives up.
fn fail<T>(message: impl std::fmt::Display) -> Result<T, Failed> {
    eprintln!("{message}");
    Err(Failed)
}

fn append_parameter(parameters: &mut String, value: &str) {
    if !parameters.is_empty() {
        parameters.push(',');
    }
    parameters.push_str(value);
}

fn split_list(value: &str, separator: char) -> impl Iterator<Item = String> + '_ {
    value
        .split(separator)
        .filter(|part| !part.is_empty())
        .map(str::to_string)
}

fn has_no_value(flag: &str) -> bool {
    matches!(
        flag,
        "-h" | "--help"
            | "--disallow_services"
            | "--include_imports"
            | "--include_source_info"
            | "--retain_options"
            | "--version"
            | "--decode_raw"
            | "--notices"
            | "--experimental_editions"
            | "--print_free_field_numbers"
            | "--experimental_allow_proto3_optional"
            | "--deterministic_output"
            | "--unsafe_allow_out_dir_escape"
            | "--fatal_warnings"
    )
}

/// An argument split into flag and value. Input files have no flag; the value
/// is `None` when it is the next argument.
fn split_argument(argument: &str) -> (String, Option<String>) {
    if !argument.starts_with('-') || argument == "-" {
        return (String::new(), Some(argument.to_string()));
    }
    let (flag, value) = if argument.starts_with("--") {
        match argument.split_once('=') {
            Some((flag, value)) => (flag, Some(value)),
            None => (argument, None),
        }
    } else {
        let end = argument
            .char_indices()
            .nth(2)
            .map_or(argument.len(), |(i, _)| i);
        let (flag, value) = argument.split_at(end);
        (flag, Some(value).filter(|value| !value.is_empty()))
    };
    let value = value.or(has_no_value(flag).then_some(""));
    (flag.to_string(), value.map(str::to_string))
}

/// Replaces `@file` arguments by the lines of the file.
fn expand_argument_files(arguments: &[String]) -> Result<Vec<String>, Failed> {
    let mut expanded = Vec::new();
    for argument in arguments {
        let Some(name) = argument.strip_prefix('@') else {
            expanded.push(argument.clone());
            continue;
        };
        let Ok(contents) = std::fs::read(name) else {
            return fail(format!("Failed to open argument file: {name}"));
        };
        let contents = String::from_utf8_lossy(&contents);
        expanded.extend(contents.split_terminator('\n').map(str::to_string));
    }
    Ok(expanded)
}

impl<'p> Arguments<'p> {
    fn new(program: &'p Program, executable: String) -> Self {
        Self {
            program,
            executable,
            mode: Mode::Compile,
            proto_path: Vec::new(),
            input_files: Vec::new(),
            direct_dependencies: AllowedImports::new(
                "File is imported but not declared in --direct_dependencies: %s",
            ),
            option_dependencies: AllowedImports::new(
                "File is option imported but not declared in --option_dependencies: %s",
            ),
            allowed_public_imports: None,
            output_directives: Vec::new(),
            generator_parameters: HashMap::new(),
            plugin_parameters: HashMap::new(),
            plugins: HashMap::new(),
            plugin_command_prefixes: HashMap::new(),
            descriptor_set_in: Vec::new(),
            descriptor_set_out: None,
            dependency_out: None,
            edition_defaults_out: None,
            edition_defaults_minimum: None,
            edition_defaults_maximum: None,
            include_imports: false,
            include_source_info: false,
            retain_options: false,
            disallow_services: false,
            unsafe_allow_out_dir_escape: false,
            deterministic_output: false,
            experimental_editions: false,
            fatal_warnings: false,
            error_format: ErrorFormat::Gcc,
        }
    }

    /// Parses the command line. The first argument is the name of the program.
    pub(crate) fn parse(program: &'p Program, command_line: &[String]) -> Result<Self, Exit> {
        let (executable, arguments) = match command_line.split_first() {
            Some((executable, arguments)) => (executable.clone(), arguments),
            None => ("protoc-rs".to_string(), command_line),
        };
        let mut parsed = Self::new(program, executable);
        let arguments = expand_argument_files(arguments)?;
        if arguments.is_empty() {
            parsed.print_help();
            return Err(Exit::Done);
        }
        let mut arguments = arguments.into_iter().peekable();
        while let Some(argument) = arguments.next() {
            let (flag, value) = split_argument(&argument);
            let value = value.or_else(|| arguments.next_if(|next| !next.starts_with('-')));
            let Some(value) = value else {
                eprintln!("Missing value for flag: {flag}");
                if flag == "--decode" {
                    eprintln!("To decode an unknown message, use --decode_raw.");
                }
                return Err(Exit::Failed);
            };
            match flag.as_str() {
                "-h" | "--help" => {
                    parsed.print_help();
                    return Err(Exit::Done);
                }
                "--version" => {
                    if !program.version_info.is_empty() {
                        println!("{}", program.version_info);
                    }
                    println!("libprotoc {PROTOC_VERSION}");
                    return Err(Exit::Done);
                }
                "--notices" => {
                    println!("{NOTICES}");
                    return Err(Exit::Done);
                }
                _ => parsed.interpret(&flag, value)?,
            }
        }
        parsed.check()?;
        Ok(parsed)
    }

    fn print_help(&self) {
        println!("Usage: {} [OPTION] PROTO_FILES", self.executable);
        print!("{HELP_OPTIONS}");
        for generator in &self.program.generators {
            println!(
                "  {:<27} {}",
                format!("{}=OUT_DIR", generator.flag),
                generator.help
            );
        }
        print!("{HELP_ARGUMENT_FILE}");
    }

    fn interpret(&mut self, flag: &str, value: String) -> Result<(), Failed> {
        match flag {
            "" => self.add_input_file(value),
            "-I" | "--proto_path" => self.add_proto_path(&value),
            "--direct_dependencies" => {
                set_allowed_imports(&mut self.direct_dependencies, flag, "direct", &value)
            }
            "--direct_dependencies_violation_msg" => {
                self.direct_dependencies.message = value;
                Ok(())
            }
            "--option_dependencies" => {
                set_allowed_imports(&mut self.option_dependencies, flag, "option", &value)
            }
            "--option_dependencies_violation_msg" => {
                self.option_dependencies.message = value;
                Ok(())
            }
            "--allowed_public_imports" => {
                let allowed = self.allowed_public_imports.get_or_insert_with(HashSet::new);
                allowed.extend(split_list(&value, ':'));
                Ok(())
            }
            "--descriptor_set_in" => self.set_descriptor_set_in(flag, &value),
            "-o" | "--descriptor_set_out" => {
                let is_compiling = self.mode == Mode::Compile;
                set_file_name(&mut self.descriptor_set_out, flag, value.clone())?;
                match is_compiling {
                    true => Ok(()),
                    false => fail(
                        "Cannot use --encode or --decode and generate descriptors at the same \
                         time.",
                    ),
                }
            }
            "--source_code_info_out" => fail(format!("{flag} not yet supported.")),
            "--dependency_out" => {
                set_file_name(&mut self.dependency_out, flag, value)?;
                match self.descriptor_set_in.is_empty() {
                    true => Ok(()),
                    false => fail(format!("{flag} cannot be used with --descriptor_set_in.")),
                }
            }
            "--edition_defaults_out" => {
                set_file_name(&mut self.edition_defaults_out, flag, value)?;
                match self.mode {
                    Mode::Compile => Ok(()),
                    _ => fail(
                        "Cannot use --encode or --decode and generate defaults at the same time.",
                    ),
                }
            }
            "--edition_defaults_minimum" => {
                set_edition(&mut self.edition_defaults_minimum, flag, &value)
            }
            "--edition_defaults_maximum" => {
                set_edition(&mut self.edition_defaults_maximum, flag, &value)
            }
            "--include_imports" => set_once(&mut self.include_imports, flag),
            "--include_source_info" => set_once(&mut self.include_source_info, flag),
            "--retain_options" => set_once(&mut self.retain_options, flag),
            "--fatal_warnings" => set_once(&mut self.fatal_warnings, flag),
            "--disallow_services" => {
                self.disallow_services = true;
                Ok(())
            }
            "--unsafe_allow_out_dir_escape" => {
                self.unsafe_allow_out_dir_escape = true;
                Ok(())
            }
            "--deterministic_output" => {
                self.deterministic_output = true;
                Ok(())
            }
            "--experimental_editions" => {
                self.experimental_editions = true;
                Ok(())
            }
            // Accepted for old scripts. Tracing only concerns the generators
            // of protoc.
            "--experimental_allow_proto3_optional" | "--enable_codegen_trace" => Ok(()),
            "--encode" | "--decode" | "--decode_raw" => self.set_codec_mode(flag, value),
            "--print_free_field_numbers" => self.set_print_mode(flag),
            "--error_format" => {
                self.error_format = match value.as_str() {
                    "gcc" => ErrorFormat::Gcc,
                    "msvs" => ErrorFormat::Msvs,
                    _ => return fail(format!("Unknown error format: {value}")),
                };
                Ok(())
            }
            "--plugin" => {
                let file_name = |path: &str| path.rsplit('/').next().map(str::to_string);
                let (name, path) = match value.split_once('=') {
                    Some((name, path)) => (name.to_string(), path.to_string()),
                    None => (file_name(&value).unwrap_or_default(), value),
                };
                self.plugins.insert(name, path);
                Ok(())
            }
            _ => self.interpret_generator_flag(flag, value),
        }
    }

    fn add_input_file(&mut self, value: String) -> Result<(), Failed> {
        if value.is_empty() {
            return fail(format!(
                "You seem to have passed an empty string as one of the arguments to {}.  This is \
                 actually sort of hard to do.  Congrats.  Unfortunately it is not valid input so \
                 the program is going to die now.",
                self.executable
            ));
        }
        self.input_files.push(value);
        Ok(())
    }

    fn add_proto_path(&mut self, value: &str) -> Result<(), Failed> {
        let separator = if is_absolute_windows_path_start(value) {
            ';'
        } else {
            PATH_SEPARATOR
        };
        for part in split_list(value, separator) {
            let (virtual_path, disk_path) = part.split_once('=').unwrap_or(("", &part));
            if disk_path.is_empty() {
                return fail(
                    "--proto_path passed empty directory name.  (Use \".\" for current \
                     directory.)",
                );
            }
            let mut mapping = (virtual_path.to_string(), disk_path.to_string());
            if !Path::new(disk_path).exists() {
                if Path::new(&part).exists() {
                    mapping = (String::new(), part.clone());
                } else {
                    eprintln!("{disk_path}: warning: directory does not exist.");
                }
            }
            self.proto_path.push(mapping);
        }
        Ok(())
    }

    fn set_descriptor_set_in(&mut self, flag: &str, value: &str) -> Result<(), Failed> {
        if !self.descriptor_set_in.is_empty() {
            return fail(format!(
                "{flag} may only be passed once. To specify multiple descriptor sets, pass them \
                 all as a single parameter separated by '{PATH_SEPARATOR}'."
            ));
        }
        if value.is_empty() {
            return fail(format!("{flag} requires a non-empty value."));
        }
        if self.dependency_out.is_some() {
            return fail(format!("{flag} cannot be used with --dependency_out."));
        }
        self.descriptor_set_in = split_list(value, PATH_SEPARATOR).collect();
        Ok(())
    }

    fn has_output(&self) -> bool {
        !self.output_directives.is_empty() || self.descriptor_set_out.is_some()
    }

    fn set_codec_mode(&mut self, flag: &str, value: String) -> Result<(), Failed> {
        if self.mode != Mode::Compile {
            return fail("Only one of --encode and --decode can be specified.");
        }
        if self.has_output() {
            return fail(format!(
                "Cannot use {flag} and generate code or descriptors at the same time."
            ));
        }
        self.mode = match (flag, value.is_empty()) {
            ("--decode_raw", true) => Mode::DecodeRaw,
            ("--decode_raw", false) => return fail("--decode_raw does not take a parameter."),
            (_, true) => {
                eprintln!("Type name for {flag} cannot be blank.");
                if flag == "--decode" {
                    eprintln!("To decode an unknown message, use --decode_raw.");
                }
                return Err(Failed);
            }
            ("--encode", false) => Mode::Encode(value),
            _ => Mode::Decode(value),
        };
        Ok(())
    }

    fn set_print_mode(&mut self, flag: &str) -> Result<(), Failed> {
        if self.mode != Mode::Compile {
            return fail(format!(
                "Cannot use {flag} and use --encode, --decode or print other info at the same \
                 time."
            ));
        }
        if self.has_output() {
            return fail(format!(
                "Cannot use {flag} and generate code or descriptors at the same time."
            ));
        }
        self.mode = Mode::PrintFreeNumbers;
        Ok(())
    }

    fn interpret_generator_flag(&mut self, flag: &str, value: String) -> Result<(), Failed> {
        let program = self.program;
        let generator = program.find_by_flag(flag);
        let is_plugin_flag = program.plugin_prefix.is_some() && flag.ends_with("_out");
        if generator.is_some() || is_plugin_flag {
            return self.add_output_directive(flag, generator, &value);
        }
        if let Some(generator) = program.find_by_option_flag(flag) {
            let parameters = self
                .generator_parameters
                .entry(generator.flag.as_ref())
                .or_default();
            append_parameter(parameters, &value);
        } else if flag.starts_with("--") && flag.ends_with("_opt") {
            let parameters = self
                .plugin_parameters
                .entry(program.plugin_name(flag))
                .or_default();
            append_parameter(parameters, &value);
        } else if flag.starts_with("--") && flag.ends_with("_prefix") {
            return self.set_plugin_command_prefix(flag, &value);
        } else {
            return fail(format!("Unknown flag: {flag}"));
        }
        Ok(())
    }

    fn set_plugin_command_prefix(&mut self, flag: &str, value: &str) -> Result<(), Failed> {
        let plugin = self.program.plugin_name(flag);
        if self.plugin_command_prefixes.contains_key(&plugin) {
            return fail(format!("{flag} may only be passed once."));
        }
        if value.contains(['"', '\'']) {
            return fail(format!(
                "{flag}: quotes are not supported in the value. Use a wrapper script for more \
                 complex invocations."
            ));
        }
        let tokens = value
            .split([' ', '\t'])
            .filter(|token| !token.trim().is_empty());
        let tokens: Vec<String> = tokens.map(str::to_string).collect();
        if tokens.is_empty() {
            return fail(format!("{flag} requires a non-empty value."));
        }
        self.plugin_command_prefixes.insert(plugin, tokens);
        Ok(())
    }

    fn add_output_directive(
        &mut self,
        flag: &str,
        generator: Option<&'p Generator>,
        value: &str,
    ) -> Result<(), Failed> {
        if self.mode != Mode::Compile {
            return fail(
                "Cannot use --encode, --decode or print .proto info and generate code at the same \
                 time.",
            );
        }
        let (parameter, location) = match value.split_once(':') {
            Some(parts) if !is_absolute_windows_path(value) => parts,
            _ => ("", value),
        };
        self.output_directives.push(OutputDirective {
            name: flag.to_string(),
            generator,
            parameter: parameter.to_string(),
            location: location.to_string(),
        });
        Ok(())
    }

    /// Checks that the flags make sense together.
    fn check(&mut self) -> Result<(), Failed> {
        self.use_registered_plugins();
        self.check_plugin_parameters()?;
        if self.proto_path.is_empty() && self.descriptor_set_in.is_empty() {
            self.proto_path.push((String::new(), ".".to_string()));
        }
        let has_input = !self.input_files.is_empty() || !self.descriptor_set_in.is_empty();
        let is_input_missing = match self.mode {
            Mode::Compile => self.input_files.is_empty(),
            Mode::DecodeRaw if has_input => {
                return fail("When using --decode_raw, no input files should be given.");
            }
            Mode::DecodeRaw => false,
            Mode::Encode(_) | Mode::Decode(_) | Mode::PrintFreeNumbers => !has_input,
        };
        if is_input_missing {
            return fail("Missing input file.");
        }
        let is_compiling = self.mode == Mode::Compile;
        if is_compiling && !self.has_output() && self.edition_defaults_out.is_none() {
            return fail("Missing output directives.");
        }
        if !is_compiling && self.dependency_out.is_some() {
            return fail("Can only use --dependency_out=FILE when generating code.");
        }
        if !matches!(self.mode, Mode::Encode(_)) && self.deterministic_output {
            return fail("Can only use --deterministic_output with --encode.");
        }
        if self.dependency_out.is_some() && self.input_files.len() > 1 {
            return fail("Can only process one input file when using --dependency_out=FILE.");
        }
        if self.descriptor_set_out.is_none() {
            self.warn_about_unused_flags();
        }
        Ok(())
    }

    /// A plugin given with `--plugin` replaces the generator with the same
    /// flag if that is not one `protoc` has too.
    fn use_registered_plugins(&mut self) {
        for directive in &mut self.output_directives {
            let plugin = self.program.plugin_name(&directive.name);
            let is_replaceable = directive.generator.is_some_and(Generator::is_replaceable);
            if !is_replaceable || !self.plugins.contains_key(&plugin) {
                continue;
            }
            if let Some(generator) = directive.generator.take() {
                if let Some(parameters) = self.generator_parameters.remove(generator.flag.as_ref())
                {
                    self.plugin_parameters.insert(plugin, parameters);
                }
            }
        }
    }

    fn check_plugin_parameters(&self) -> Result<(), Failed> {
        let directives = self
            .output_directives
            .iter()
            .filter(|d| d.generator.is_none());
        let program = self.program;
        let used: HashSet<String> = directives.map(|d| program.plugin_name(&d.name)).collect();
        let is_known = |plugin: &String| self.plugins.contains_key(plugin) || used.contains(plugin);
        let mut unknown: Vec<&String> = self
            .plugin_parameters
            .keys()
            .filter(|plugin| !is_known(plugin))
            .collect();
        unknown.sort();
        for plugin in &unknown {
            let prefix = program.plugin_name("");
            let name = plugin.strip_prefix(&prefix).unwrap_or(plugin);
            eprintln!("Unknown flag: --{name}_opt");
        }
        match unknown.is_empty() {
            true => Ok(()),
            false => Err(Failed),
        }
    }

    fn warn_about_unused_flags(&self) {
        let or_source_info = " or --source_code_info_out";
        let flags = [
            (self.include_imports, "--include_imports", or_source_info),
            (self.include_source_info, "--include_source_info", ""),
            (self.retain_options, "--retain_options", or_source_info),
        ];
        for (_, flag, other) in flags.iter().filter(|(is_set, ..)| *is_set) {
            eprintln!("{flag} only makes sense when combined with --descriptor_set_out{other}.");
        }
    }
}

fn set_once(target: &mut bool, flag: &str) -> Result<(), Failed> {
    if *target {
        return fail(format!("{flag} may only be passed once."));
    }
    *target = true;
    Ok(())
}

fn set_file_name(target: &mut Option<String>, flag: &str, value: String) -> Result<(), Failed> {
    if target.is_some() {
        return fail(format!("{flag} may only be passed once."));
    }
    if value.is_empty() {
        return fail(format!("{flag} requires a non-empty value."));
    }
    *target = Some(value);
    Ok(())
}

fn set_edition(target: &mut Option<Edition>, flag: &str, value: &str) -> Result<(), Failed> {
    if target.is_some() {
        return fail(format!("{flag} may only be passed once."));
    }
    *target = Edition::from_name(value);
    match target {
        Some(_) => Ok(()),
        None => fail(format!("{flag} unknown edition \"{value}\".")),
    }
}

fn set_allowed_imports(
    target: &mut AllowedImports,
    flag: &str,
    kind: &str,
    value: &str,
) -> Result<(), Failed> {
    if target.names.is_some() {
        return fail(format!(
            "{flag} may only be passed once. To specify multiple {kind} dependencies, pass them \
             all as a single parameter separated by ':'."
        ));
    }
    target.names = Some(split_list(value, ':').collect());
    Ok(())
}
