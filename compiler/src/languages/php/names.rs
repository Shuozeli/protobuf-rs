//! Names of classes and files.

use crate::analyzer::pool::{DescriptorPool, EnumId, FileId, MessageId, OneofId};
use crate::languages::php::Context;
use crate::schema::FileOptions;

const RESERVED_NAMES: [&str; 83] = [
    "abstract",
    "and",
    "array",
    "as",
    "bool",
    "break",
    "callable",
    "case",
    "catch",
    "class",
    "clone",
    "const",
    "continue",
    "declare",
    "default",
    "die",
    "do",
    "echo",
    "else",
    "elseif",
    "empty",
    "enddeclare",
    "endfor",
    "endforeach",
    "endif",
    "endswitch",
    "endwhile",
    "eval",
    "exit",
    "extends",
    "false",
    "final",
    "finally",
    "float",
    "fn",
    "for",
    "foreach",
    "function",
    "global",
    "goto",
    "if",
    "implements",
    "include",
    "include_once",
    "instanceof",
    "insteadof",
    "int",
    "interface",
    "isset",
    "iterable",
    "list",
    "match",
    "mixed",
    "namespace",
    "never",
    "new",
    "null",
    "object",
    "or",
    "parent",
    "print",
    "private",
    "protected",
    "public",
    "readonly",
    "require",
    "require_once",
    "return",
    "self",
    "static",
    "string",
    "switch",
    "throw",
    "trait",
    "true",
    "try",
    "unset",
    "use",
    "var",
    "void",
    "while",
    "xor",
    "yield",
];

/// Reserved names that constants can have nevertheless.
const CONSTANT_NAMES: [&str; 15] = [
    "bool", "false", "float", "int", "iterable", "mixed", "never", "null", "object", "parent",
    "readonly", "self", "string", "true", "void",
];

const EMPTY_FILE: &str = "google/protobuf/empty.proto";
const EMPTY_METADATA_FILE: &str = "GPBMetadata/Google/Protobuf/GPBEmpty.php";
const DESCRIPTOR_METADATA_FILE: &str = "GPBMetadata/Google/Protobuf/Internal/Descriptor.php";
const DESCRIPTOR_NAMESPACE: &str = "Google\\Protobuf\\Internal";

fn is_reserved_name(name: &str) -> bool {
    RESERVED_NAMES.contains(&name.to_ascii_lowercase().as_str())
}

fn file_options(pool: &DescriptorPool, file: FileId) -> Option<&FileOptions> {
    pool[file].settings.options.as_ref()
}

/// What has to come before the name of a class.
pub(crate) fn reserved_name_prefix(
    pool: &DescriptorPool,
    file: FileId,
    name: &str,
) -> &'static str {
    match (is_reserved_name(name), pool[file].package.as_str()) {
        (false, _) => "",
        (true, "google.protobuf") => "GPB",
        (true, _) => "PB",
    }
}

/// Name of the constant for an enum value.
pub(crate) fn constant_name(name: &str) -> String {
    let is_valid = CONSTANT_NAMES.contains(&name.to_ascii_lowercase().as_str());
    match is_reserved_name(name) && !is_valid {
        true => format!("PB{name}"),
        false => name.to_string(),
    }
}

/// Name of a class inside the namespace of its file. The names of the
/// messages around it come before it.
fn relative_class_name(
    pool: &DescriptorPool,
    file: FileId,
    name: &str,
    mut containing: Option<MessageId>,
) -> String {
    let prefix = file_options(pool, file).and_then(|options| options.php_class_prefix.as_deref());
    let prefix = prefix.filter(|prefix| !prefix.is_empty());
    let with_prefix = |name: &str| {
        let prefix = prefix.unwrap_or_else(|| reserved_name_prefix(pool, file, name));
        format!("{prefix}{name}")
    };
    let mut result = with_prefix(name);
    while let Some(message) = containing {
        result = format!("{}\\{result}", with_prefix(&pool[message].name));
        containing = pool[message].containing_type;
    }
    result
}

/// Turns a package into a namespace.
fn package_namespace(package: &str) -> String {
    let segments = package.split('.').map(|segment| {
        let mut segment = segment.to_string();
        if let Some(first) = segment.get_mut(..1) {
            first.make_ascii_uppercase();
        }
        match is_reserved_name(&segment) {
            true => format!("PB{segment}"),
            false => segment,
        }
    });
    segments.collect::<Vec<_>>().join("\\")
}

fn full_class_name(pool: &DescriptorPool, file: FileId, is_internal: bool, name: String) -> String {
    let namespace = file_options(pool, file).and_then(|options| options.php_namespace.clone());
    let package = &pool[file].package;
    let namespace = match namespace {
        Some(namespace) => namespace,
        None if package.is_empty() => String::new(),
        None if is_internal => DESCRIPTOR_NAMESPACE.to_string(),
        None => package_namespace(package),
    };
    match namespace.is_empty() {
        true => name,
        false => format!("{namespace}\\{name}"),
    }
}

/// Name of the class for a message, with the namespace.
pub(crate) fn message_class_name(context: Context, id: MessageId) -> String {
    let pool = context.pool;
    let node = &pool[id];
    let name = relative_class_name(pool, node.file, &node.name, node.containing_type);
    full_class_name(pool, node.file, context.options.is_internal, name)
}

/// Name of the class for an enum, with the namespace.
pub(crate) fn enum_class_name(context: Context, id: EnumId) -> String {
    let pool = context.pool;
    let node = &pool[id];
    let name = relative_class_name(pool, node.file, &node.name, node.containing_type);
    full_class_name(pool, node.file, context.options.is_internal, name)
}

pub(crate) fn class_file_name(class: &str) -> String {
    class.replace('\\', "/") + ".php"
}

/// Namespace, if there is one, and name of a class.
pub(crate) fn split_class_name(class: &str) -> (Option<&str>, &str) {
    match class.rsplit_once('\\') {
        Some((namespace, name)) => (Some(namespace), name),
        None => (None, class),
    }
}

/// Name of the file with the descriptor of a `.proto` file.
pub(crate) fn metadata_file_name(pool: &DescriptorPool, file: FileId, is_internal: bool) -> String {
    let name = pool[file].name.as_str();
    if name == EMPTY_FILE {
        return EMPTY_METADATA_FILE.to_string();
    }
    if is_internal {
        return DESCRIPTOR_METADATA_FILE.to_string();
    }
    let stem = name.rsplit_once('.').map_or(name, |(stem, _)| stem);
    let (directory, base) = match stem.rsplit_once('/') {
        Some((directory, base)) => (Some(directory), base),
        // There is only a directory if its name has the last dot.
        None => (name.contains('/').then_some(stem), stem),
    };
    let segment = |text: &str| {
        let text = camel_case(text);
        format!("{}{text}", reserved_name_prefix(pool, file, &text))
    };
    let mut result = String::new();
    let namespace = file_options(pool, file).and_then(|o| o.php_metadata_namespace.as_deref());
    match namespace {
        Some("" | "\\") => {}
        Some(namespace) => {
            result = namespace.replace('\\', "/");
            if !result.ends_with('/') {
                result.push('/');
            }
        }
        None => {
            result.push_str("GPBMetadata/");
            for name in directory.iter().flat_map(|directory| directory.split('/')) {
                result += &(segment(name) + "/");
            }
        }
    }
    result + &segment(base) + ".php"
}

/// Name of the class with the descriptor of a `.proto` file.
pub(crate) fn metadata_class_name(
    pool: &DescriptorPool,
    file: FileId,
    is_internal: bool,
) -> String {
    let name = metadata_file_name(pool, file, is_internal);
    let stem = name.strip_suffix(".php").unwrap_or(&name);
    stem.replace('/', "\\")
}

/// Converts a name to camel case with a capital first letter.
pub(crate) fn camel_case(name: &str) -> String {
    let mut result = String::with_capacity(name.len());
    let mut capitalizes = true;
    for c in name.chars() {
        match c {
            'a'..='z' if capitalizes => result.push(c.to_ascii_uppercase()),
            'a'..='z' | 'A'..='Z' | '0'..='9' => result.push(c),
            _ => {}
        }
        capitalizes = !c.is_ascii_alphabetic();
    }
    if name.ends_with('#') {
        result.push('_');
    }
    result
}

/// The oneofs of a message, without those made for proto3 `optional`.
pub(crate) fn real_oneofs(
    pool: &DescriptorPool,
    message: MessageId,
) -> impl Iterator<Item = OneofId> + '_ {
    let oneofs = pool[message].oneofs.iter().copied();
    oneofs.filter(|oneof| !pool.is_synthetic(*oneof))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn camel_case_capitalizes_after_other_characters() {
        // Arrange
        let names = ["foo_bar", "fooBar", "FOO_BAR", "foo2bar", "foo#"];

        // Act
        let converted = names.map(camel_case);

        // Assert
        assert_eq!(converted, ["FooBar", "FooBar", "FOOBAR", "Foo2Bar", "Foo_"]);
    }

    #[test]
    fn reserved_words_in_packages_get_a_prefix() {
        // Arrange
        let package = "foo.list.barBaz";

        // Act
        let namespace = package_namespace(package);

        // Assert
        assert_eq!(namespace, "Foo\\PBList\\BarBaz");
    }

    #[test]
    fn some_reserved_words_are_valid_constants() {
        // Arrange
        let names = ["CLASS", "Null", "other"];

        // Act
        let constants = names.map(constant_name);

        // Assert
        assert_eq!(constants, ["PBCLASS", "Null", "other"]);
    }
}
