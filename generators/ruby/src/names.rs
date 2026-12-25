//! Names of modules and constants in Ruby code.

use protoc_rs_analyzer::pool::File;
use protoc_rs_generator::Printer;

/// Characters that could smuggle code into the generated files.
const BANNED_PACKAGE_CHARACTERS: &str = ";`{}()'\"$#=<>|&[]/\\@%\n\r!?*~^,\0";

fn ruby_package(file: &File) -> Option<&str> {
    let options = file.settings.options.as_ref()?;
    options.ruby_package.as_deref()
}

pub fn check_ruby_package(file: &File) -> Result<(), String> {
    let package = ruby_package(file).unwrap_or_default();
    match package
        .chars()
        .find(|c| BANNED_PACKAGE_CHARACTERS.contains(*c))
    {
        Some(c) => Err(format!(
            "Invalid character in ruby_package option: character '{c}' is not allowed because it \
             could enable code injection."
        )),
        None => Ok(()),
    }
}

/// What to `require` for a `.proto` file.
pub fn require_name(proto_file: &str) -> String {
    let name = proto_file.rsplit_once('.').map(|(name, _)| name);
    format!("{}_pb", name.unwrap_or(proto_file))
}

/// Turns a part of a package into the name of a module, so `foo_bar` into
/// `FooBar`.
fn package_to_module(name: &str) -> String {
    let words = name.split('_');
    let words = words.map(|word| {
        let mut word = word.to_string();
        if let Some(first) = word.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        word
    });
    words.collect()
}

/// The package of a file for Ruby, and whether it is written like in Ruby, with
/// `::` between its parts.
fn package_of(file: &File) -> (&str, bool) {
    match ruby_package(file) {
        Some(package) => (package, package.contains("::")),
        None => (&file.package, false),
    }
}

/// The modules around the types of a file.
fn modules(file: &File) -> Vec<String> {
    let (package, is_ruby_name) = package_of(file);
    let separator = if is_ruby_name { "::" } else { "." };
    let parts = package.split_terminator(separator);
    if is_ruby_name {
        parts.map(str::to_string).collect()
    } else {
        parts.map(package_to_module).collect()
    }
}

/// Full name of the module around the types of a file, empty if there is none.
pub fn module_path(file: &File) -> String {
    let (package, is_ruby_name) = package_of(file);
    let mut path = String::new();
    if is_ruby_name {
        path.push_str(package);
    } else {
        for part in package.split('.') {
            if !path.is_empty() {
                path.push_str("::");
            }
            path.push_str(&package_to_module(part));
        }
    }
    if !path.is_empty() {
        path.insert_str(0, "::");
    }
    path
}

/// Turns the name of a type into a constant, which has to start with an upper
/// case letter.
pub fn constant(name: &str) -> String {
    let mut name = name.to_string();
    if !name.starts_with(|c: char| c.is_ascii_alphabetic()) {
        return format!("PB_{name}");
    }
    name[..1].make_ascii_uppercase();
    name
}

/// Runs a function inside the modules of a file.
pub fn write_in_modules(printer: &mut Printer, file: &File, write: impl FnOnce(&mut Printer)) {
    let modules = modules(file);
    for module in &modules {
        printer.print(&[("name", module)], "module $name$\n");
        printer.indent();
    }
    write(printer);
    for _ in &modules {
        printer.outdent();
        printer.print(&[], "end\n");
    }
}
