//! The prefixes that keep class names of different packages apart.

use crate::analyzer::pool::{DescriptorPool, File, FileId};
use crate::languages::objc::line_file::{read_lines, trim_spaces};
use crate::languages::objc::names::package_to_camel_case;
use crate::languages::objc::options::Environment;
use std::cell::OnceCell;
use std::collections::{BTreeMap, HashSet};

/// Files without a package are listed by their name after this.
const NO_PACKAGE: &str = "no_package:";

fn is_enabled(environment: Environment, name: &str) -> bool {
    environment(name).is_some_and(|value| value.eq_ignore_ascii_case("yes"))
}

/// The `objc_class_prefix` option of a file.
pub fn prefix_option(file: &File) -> Option<&str> {
    file.settings.options.as_ref()?.objc_class_prefix.as_deref()
}

/// Under which name a file is in the files with prefixes.
fn lookup_key(file: &File) -> String {
    match file.package.as_str() {
        "" => format!("{NO_PACKAGE}{}", file.name),
        package => package.to_string(),
    }
}

/// Reads lines such as `package = prefix`. The usage is for messages.
fn read_package_prefixes(usage: &str, path: &str) -> Result<BTreeMap<String, String>, String> {
    let mut prefixes = BTreeMap::new();
    read_lines(path, |line| {
        let (package, prefix) = line
            .split_once('=')
            .ok_or_else(|| format!("{usage} file line without equal sign: '{line}'."))?;
        let prefix = without_quotes(trim_spaces(prefix));
        prefixes.insert(trim_spaces(package).to_string(), prefix.to_string());
        Ok(())
    })?;
    Ok(prefixes)
}

fn without_quotes(text: &str) -> &str {
    let quoted = ['"', '\''].into_iter().find_map(|quote| {
        let rest = text.strip_prefix(quote)?;
        rest.strip_suffix(quote)
    });
    quoted.unwrap_or(text)
}

/// How to make prefixes for files that do not set one.
#[derive(Debug)]
pub struct PrefixOptions {
    /// File that lists the prefixes of packages.
    pub mappings_path: String,
    /// Whether the name of the package becomes the prefix.
    pub uses_package: bool,
    /// File that lists packages whose name does not become the prefix.
    pub exceptions_path: String,
    /// Comes before prefixes made from the name of the package.
    pub forced_prefix: String,
}

impl PrefixOptions {
    pub fn from_environment(environment: Environment) -> Self {
        let text = |name| environment(name).unwrap_or_default();
        Self {
            mappings_path: String::new(),
            uses_package: is_enabled(environment, "GPB_OBJC_USE_PACKAGE_AS_PREFIX"),
            exceptions_path: text("GPB_OBJC_PACKAGE_PREFIX_EXCEPTIONS_PATH"),
            forced_prefix: text("GPB_OBJC_USE_PACKAGE_AS_PREFIX_PREFIX"),
        }
    }
}

/// The prefix of the names of a file.
#[derive(Debug, Default)]
pub struct FilePrefix {
    pub text: String,
    /// Whether it is the name of the package.
    pub is_from_package: bool,
}

impl From<&str> for FilePrefix {
    fn from(text: &str) -> Self {
        Self {
            text: text.to_string(),
            is_from_package: false,
        }
    }
}

/// Finds the prefixes of files.
pub struct Prefixes<'a> {
    options: &'a PrefixOptions,
    /// Prefixes by package.
    mappings: OnceCell<BTreeMap<String, String>>,
    exceptions: OnceCell<HashSet<String>>,
}

impl<'a> Prefixes<'a> {
    pub fn new(options: &'a PrefixOptions) -> Self {
        Self {
            options,
            mappings: OnceCell::new(),
            exceptions: OnceCell::new(),
        }
    }

    pub fn of_file(&self, file: &File) -> FilePrefix {
        if let Some(prefix) = prefix_option(file) {
            return prefix.into();
        }
        let mapped = self.mapped_prefix(file);
        if !mapped.is_empty() {
            return mapped.as_str().into();
        }
        if !self.options.uses_package || self.is_exception(&file.package) {
            return FilePrefix::default();
        }
        let mut package = package_to_camel_case(&file.package);
        if !package.is_empty() {
            package.push('_');
        }
        FilePrefix {
            text: format!("{}{package}", self.options.forced_prefix),
            is_from_package: true,
        }
    }

    fn mapped_prefix(&self, file: &File) -> String {
        let mappings = self.mappings.get_or_init(|| {
            let path = self.options.mappings_path.as_str();
            let prefixes = match path {
                "" => return BTreeMap::new(),
                _ => read_package_prefixes("Package to prefixes", path),
            };
            prefixes.unwrap_or_else(|error| {
                eprintln!("{error}");
                BTreeMap::new()
            })
        });
        let prefix = mappings.get(&lookup_key(file));
        prefix.cloned().unwrap_or_default()
    }

    fn is_exception(&self, package: &str) -> bool {
        let exceptions = self.exceptions.get_or_init(|| {
            let mut packages = HashSet::new();
            let path = &self.options.exceptions_path;
            if path.is_empty() {
                return packages;
            }
            let result = read_lines(path, |line| {
                packages.insert(line.to_string());
                Ok(())
            });
            if let Err(error) = result {
                eprintln!("{error}");
            }
            packages
        });
        exceptions.contains(package)
    }
}

/// What to check about the prefixes of the files to generate code for.
#[derive(Debug)]
pub struct ValidationOptions {
    /// File that lists the prefixes of packages, or `-` for no checks.
    pub expected_prefixes_path: String,
    /// Names of files that are not checked.
    pub suppressions: Vec<String>,
    /// Whether all prefixes have to be in the file.
    pub must_be_registered: bool,
    /// Whether all files need a prefix.
    pub are_required: bool,
}

impl ValidationOptions {
    pub fn from_environment(environment: Environment) -> Self {
        let text = |name| environment(name).unwrap_or_default();
        let mut options = Self {
            expected_prefixes_path: text("GPB_OBJC_EXPECTED_PACKAGE_PREFIXES"),
            suppressions: Vec::new(),
            must_be_registered: is_enabled(environment, "GPB_OBJC_PREFIXES_MUST_BE_REGISTERED"),
            are_required: is_enabled(environment, "GPB_OBJC_REQUIRE_PREFIXES"),
        };
        options.suppress(&text("GPB_OBJC_EXPECTED_PACKAGE_PREFIXES_SUPPRESSIONS"));
        options
    }

    /// Adds file names that are separated by `;`.
    pub fn suppress(&mut self, names: &str) {
        let names = names.split(';').filter(|name| !name.is_empty());
        self.suppressions.extend(names.map(str::to_string));
    }

    /// Checks the prefixes of files. Prints warnings and returns the first
    /// error.
    pub fn validate(&self, pool: &DescriptorPool, files: &[FileId]) -> Result<(), String> {
        for file in files {
            validate_characters(&pool[*file])?;
        }
        let path = self.expected_prefixes_path.as_str();
        let expected = match path {
            "-" => return Ok(()),
            "" => BTreeMap::new(),
            _ => read_package_prefixes("Expected prefixes", path)?,
        };
        let files = files.iter().map(|file| &pool[*file]);
        for file in files.filter(|file| !self.suppressions.contains(&file.name)) {
            self.validate_file(file, &expected)?;
        }
        Ok(())
    }

    fn validate_file(
        &self,
        file: &File,
        expected: &BTreeMap<String, String>,
    ) -> Result<(), String> {
        let option = prefix_option(file);
        let name = &file.name;
        let key = lookup_key(file);
        if let Some(expected) = expected.get(&key) {
            return validate_expected(file, expected);
        }
        let Some(prefix) = option else {
            if self.are_required {
                return Err(format!(
                    "error: '{name}' does not have a required 'option objc_class_prefix'."
                ));
            }
            return Ok(());
        };
        let path = &self.expected_prefixes_path;
        if !prefix.is_empty() {
            if let Some(owner) = owner_of_prefix(expected, prefix) {
                return Err(format!(
                    "error: Found 'option objc_class_prefix = \"{prefix}\";' in '{name}'; that \
                     prefix is already used for {owner} It can only be reused by adding '{key} = \
                     {prefix}' to the expected prefixes file ({path})."
                ));
            }
            print_style_warnings(prefix, name);
        }
        if path.is_empty() {
            return Ok(());
        }
        let shown = match prefix {
            "" => "\"\"",
            _ => prefix,
        };
        if self.must_be_registered {
            return Err(format!(
                "error: '{name}' has 'option objc_class_prefix = \"{prefix}\";', but it is not \
                 registered. Add '{key} = {shown}' to the expected prefixes file ({path})."
            ));
        }
        eprintln!(
            "protoc:0: warning: Found unexpected 'option objc_class_prefix = \"{prefix}\";' in \
             '{name}'; consider adding '{key} = {shown}' to the expected prefixes file ({path})."
        );
        Ok(())
    }
}

/// Prefixes become part of the code, so they must not have characters that
/// mean something there.
fn validate_characters(file: &File) -> Result<(), String> {
    let prefix = prefix_option(file).unwrap_or_default();
    let is_allowed = |c: char| c.is_ascii_alphanumeric() || c == '_';
    if prefix.chars().all(is_allowed) {
        return Ok(());
    }
    Err(format!(
        "error: Invalid 'option objc_class_prefix = \"{prefix}\";' in '{}'; it must contain only \
         letters, digits and '_'.",
        file.name
    ))
}

/// Compares the prefix of a file with the one listed for its package.
fn validate_expected(file: &File, expected: &str) -> Result<(), String> {
    let prefix = prefix_option(file);
    if prefix == Some(expected) {
        return Ok(());
    }
    let mut message = format!("error: Expected 'option objc_class_prefix = \"{expected}\";'");
    if !file.package.is_empty() {
        message += &format!(" for package '{}'", file.package);
    }
    message += &format!(" in '{}'", file.name);
    if let Some(prefix) = prefix {
        message += &format!("; but found '{prefix}' instead");
    }
    Err(message + ".")
}

/// Describes the package, or else the file, that a prefix is listed for.
fn owner_of_prefix(expected: &BTreeMap<String, String>, prefix: &str) -> Option<String> {
    let mut file_owner = None;
    for (key, _) in expected.iter().filter(|(_, value)| *value == prefix) {
        match key.strip_prefix(NO_PACKAGE) {
            Some(file) => file_owner = Some(format!("file '{file}'.")),
            None => return Some(format!("'package {key};'.")),
        }
    }
    file_owner
}

fn print_style_warnings(prefix: &str, file: &str) {
    let start = format!(
        "protoc:0: warning: Invalid 'option objc_class_prefix = \"{prefix}\";' in '{file}';"
    );
    if !prefix.starts_with(|c: char| c.is_ascii_uppercase()) {
        eprintln!("{start} it should start with a capital letter.");
    }
    if prefix.len() < 3 {
        eprintln!("{start} Apple recommends they should be at least 3 characters long.");
    }
}
