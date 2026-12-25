//! Names of modules and types in Python code.

use protoc_rs_analyzer::pool::{DescriptorPool, File, FileId, MessageId};
use protoc_rs_generator::strip_proto;

const KEYWORDS: [&str; 35] = [
    "False", "None", "True", "and", "as", "assert", "async", "await", "break", "class", "continue",
    "def", "del", "elif", "else", "except", "finally", "for", "from", "global", "if", "import",
    "in", "is", "lambda", "nonlocal", "not", "or", "pass", "raise", "return", "try", "while",
    "with", "yield",
];

pub fn is_keyword(name: &str) -> bool {
    KEYWORDS.contains(&name)
}

/// Whether a part of a module name is a keyword, so that it cannot be used in
/// an `import` statement.
pub fn contains_keyword(module_name: &str) -> bool {
    module_name.split('.').any(is_keyword)
}

/// An expression for something in the module that is being generated.
pub fn resolve_keyword(name: &str) -> String {
    if is_keyword(name) {
        format!("globals()['{name}']")
    } else {
        name.to_string()
    }
}

/// The module that is generated for a file, such as `a.b_pb2`.
pub fn module_name(file: &File) -> String {
    let name = strip_proto(&file.name).replace('-', "_").replace('/', ".");
    format!("{name}_pb2")
}

/// What an imported module is called in generated modules. Underscores are
/// doubled to keep `a.b` and `a_dot_b` apart.
pub fn module_alias(file: &File) -> String {
    module_name(file).replace('_', "__").replace('.', "_dot_")
}

/// The statement that imports a module, without the `as` part.
pub fn import_statement(module_name: &str) -> String {
    match module_name.rsplit_once('.') {
        Some((package, name)) => format!("from {package} import {name}"),
        None => format!("import {module_name}"),
    }
}

pub fn file_name(pool: &DescriptorPool, file: FileId, suffix: &str) -> String {
    module_name(&pool[file]).replace('.', "/") + suffix
}

/// Names of the messages around a type and its own name, joined with
/// underscores.
pub fn joined_name(pool: &DescriptorPool, name: &str, parent: Option<MessageId>) -> String {
    match parent {
        Some(parent) => {
            let message = &pool[parent];
            let prefix = joined_name(pool, &message.name, message.containing_type);
            format!("{prefix}_{name}")
        }
        None => name.to_string(),
    }
}

/// An expression for the class of a type, such as `Outer.Inner`.
pub fn class_name(pool: &DescriptorPool, name: &str, parent: Option<MessageId>) -> String {
    let Some(parent) = parent else {
        return resolve_keyword(name);
    };
    let message = &pool[parent];
    let prefix = class_name(pool, &message.name, message.containing_type);
    if is_keyword(name) {
        format!("getattr({prefix}, '{name}')")
    } else {
        format!("{prefix}.{name}")
    }
}

pub fn has_generic_services(file: &File) -> bool {
    let options = file.settings.options.as_ref();
    !file.services.is_empty() && options.is_some_and(|o| o.py_generic_services == Some(true))
}
