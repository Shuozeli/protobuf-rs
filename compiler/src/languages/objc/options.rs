//! Options of the generator, from its parameter and the environment.

use crate::generator::parse_parameter;
use crate::languages::objc::prefixes::{PrefixOptions, ValidationOptions};

/// Looks up an environment variable.
pub type Environment<'a> = &'a dyn Fn(&str) -> Option<String>;

/// How code for extensions is written.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum ExtensionMode {
    /// As methods of classes.
    #[default]
    ClassBased,
    /// As classes and as C functions.
    Migration,
    /// As C functions.
    CFunction,
}

#[derive(Debug)]
pub struct Options {
    pub prefixes: PrefixOptions,
    pub validation: ValidationOptions,
    /// Framework that the files belong to if no mapping says otherwise.
    pub framework: String,
    /// File that maps frameworks to `.proto` files.
    pub framework_mappings_path: String,
    pub runtime_import_prefix: String,
    pub headers_use_forward_declarations: bool,
    pub strip_custom_options: bool,
    pub generate_minimal_imports: bool,
    /// Every class gets a file of its own.
    pub multi_source: bool,
    /// Leaves out what has no effect on the compiled code.
    pub strip_nonfunctional: bool,
    pub extension_mode: ExtensionMode,
    /// Macro that hides the reference to the annotations of a header.
    annotation_guard: String,
    /// Pragma that refers to the annotations of a header.
    annotation_pragma: String,
}

impl Options {
    pub fn has_class_based_extensions(&self) -> bool {
        self.extension_mode != ExtensionMode::CFunction
    }

    pub fn has_function_extensions(&self) -> bool {
        self.extension_mode != ExtensionMode::ClassBased
    }

    pub fn parse(parameter: &str, environment: Environment) -> Result<Self, String> {
        let mut options = Self {
            prefixes: PrefixOptions::from_environment(environment),
            validation: ValidationOptions::from_environment(environment),
            framework: String::new(),
            framework_mappings_path: String::new(),
            runtime_import_prefix: String::new(),
            headers_use_forward_declarations: false,
            strip_custom_options: true,
            generate_minimal_imports: true,
            multi_source: false,
            strip_nonfunctional: false,
            extension_mode: ExtensionMode::default(),
            annotation_guard: String::new(),
            annotation_pragma: String::new(),
        };
        for (key, value) in parse_parameter(parameter) {
            let flag = || {
                let error = || format!("error: Unknown value for {key}: {value}");
                parse_bool(&value).ok_or_else(error)
            };
            let validation = &mut options.validation;
            let prefixes = &mut options.prefixes;
            match key.as_str() {
                "expected_prefixes_path" => validation.expected_prefixes_path = value,
                "expected_prefixes_suppressions" => validation.suppress(&value),
                "prefixes_must_be_registered" => validation.must_be_registered = flag()?,
                "require_prefixes" => validation.are_required = flag()?,
                "generate_for_named_framework" => options.framework = value,
                "named_framework_to_proto_path_mappings_path" => {
                    options.framework_mappings_path = value;
                }
                "runtime_import_prefix" => {
                    let prefix = value.strip_suffix('/').unwrap_or(&value);
                    options.runtime_import_prefix = prefix.to_string();
                }
                "package_to_prefix_mappings_path" => prefixes.mappings_path = value,
                "use_package_as_prefix" => {
                    let error = || format!("error: Unknown use_package_as_prefix: {value}");
                    prefixes.uses_package = parse_bool(&value).ok_or_else(error)?;
                }
                "proto_package_prefix_exceptions_path" => prefixes.exceptions_path = value,
                "package_as_prefix_forced_prefix" => prefixes.forced_prefix = value,
                "headers_use_forward_declarations" => {
                    options.headers_use_forward_declarations = flag()?;
                }
                "strip_custom_options" => options.strip_custom_options = flag()?,
                "generate_minimal_imports" => options.generate_minimal_imports = flag()?,
                "experimental_multi_source_generation" => options.multi_source = flag()?,
                "experimental_strip_nonfunctional_codegen" => {
                    options.strip_nonfunctional = flag()?;
                }
                "annotation_pragma_name" => options.annotation_pragma = value,
                "annotation_guard_name" => options.annotation_guard = value,
                "extension_generation_mode" => {
                    options.extension_mode = parse_extension_mode(&value)?;
                }
                _ => return Err(format!("error: Unknown generator option: {key}")),
            }
        }
        if options.multi_source {
            options.headers_use_forward_declarations = false;
            options.generate_minimal_imports = true;
        }
        if options.strip_nonfunctional {
            options.generate_minimal_imports = true;
        }
        options.print_warnings(environment);
        Ok(options)
    }

    /// Returns an error if annotations of headers are asked for.
    pub fn check_annotations(&self) -> Result<(), String> {
        let has_guard = !self.annotation_guard.is_empty();
        let has_pragma = !self.annotation_pragma.is_empty();
        let message = match (has_guard, has_pragma) {
            (false, false) => return Ok(()),
            (true, true) => {
                "error: annotation_guard_name and annotation_pragma_name are not supported yet"
            }
            _ => {
                "error: both annotation_guard_name and annotation_pragma_name must be set to \
                 output annotations"
            }
        };
        Err(message.to_string())
    }

    fn print_warnings(&self, environment: Environment) {
        let suppressions = environment("GPB_OBJC_SUPPRESS_DEPRECATED_OPTIONS_WARNINGS");
        let suppressions = suppressions.unwrap_or_default();
        let is_shown = |name: &str| !suppressions.contains(name);
        if is_shown("dropping_objc_support") {
            eprintln!(
                "warning: Objective-C support is deprecated and will be dropped in Q1 2027. If \
                 you have questions or concerns, please file an issue at \
                 https://github.com/protocolbuffers/protobuf/issues."
            );
        }
        if self.headers_use_forward_declarations && is_shown("headers_use_forward_declarations") {
            eprintln!(
                "WARNING: headers_use_forward_declarations is enabled, this is deprecated and \
                 will be removed in the future. If you have a need for enabling it please file an \
                 issue at https://github.com/protocolbuffers/protobuf/issues with your use case."
            );
        }
        if !self.strip_custom_options && is_shown("strip_custom_options") {
            // The missing space is in the official message too.
            eprintln!(
                "WARNING: strip_custom_options is disabled, this is deprecatedand will be removed \
                 in the future. If you have a need for disabling it please file an issue at \
                 https://github.com/protocolbuffers/protobuf/issues with your use case."
            );
        }
    }
}

/// An option without a value counts as set.
fn parse_bool(value: &str) -> Option<bool> {
    match value.to_ascii_uppercase().as_str() {
        "NO" => Some(false),
        "YES" | "" => Some(true),
        _ => None,
    }
}

fn parse_extension_mode(value: &str) -> Result<ExtensionMode, String> {
    match value {
        "c_function" => Ok(ExtensionMode::CFunction),
        "class_based" => Ok(ExtensionMode::ClassBased),
        "migration" => Ok(ExtensionMode::Migration),
        _ => Err(format!(
            "error: Unknown value for extension_generation_mode. Expected one of 'c_function', \
             'class_based', or 'migration'. Got: {value}"
        )),
    }
}
