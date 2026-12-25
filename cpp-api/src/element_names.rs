//! Names of elements in messages, as `DescriptorPool::ErrorCollector` gets
//! them.

use protoc_rs::parser::ErrorLocation;
use protoc_rs::schema::{DescriptorProto, EnumDescriptorProto, FileDescriptorProto};

const FILE_MESSAGE: i32 = 4;
const FILE_ENUM: i32 = 5;
const FILE_SERVICE: i32 = 6;
const FILE_EXTENSION: i32 = 7;
const MESSAGE_FIELD: i32 = 2;
const MESSAGE_NESTED: i32 = 3;
const MESSAGE_ENUM: i32 = 4;
const MESSAGE_EXTENSION: i32 = 6;
const MESSAGE_ONEOF: i32 = 8;
const ENUM_VALUE: i32 = 2;
const SERVICE_METHOD: i32 = 2;

fn join(scope: &str, name: &Option<String>) -> String {
    let name = name.as_deref().unwrap_or_default();
    match scope {
        "" => name.to_string(),
        scope => format!("{scope}.{name}"),
    }
}

fn at<T>(items: &[T], index: i32) -> Option<&T> {
    items.get(usize::try_from(index).ok()?)
}

/// Full name of the element that a path in the file leads to or into.
pub fn element_name(file: &FileDescriptorProto, path: &[i32], location: ErrorLocation) -> String {
    let package = file.package.as_deref().unwrap_or_default();
    let found = match *path {
        [FILE_MESSAGE, i, ref rest @ ..] => {
            at(&file.message_type, i).map(|message| message_element(message, package, rest))
        }
        [FILE_ENUM, i, ref rest @ ..] => {
            at(&file.enum_type, i).map(|item| enum_element(item, package, rest))
        }
        [FILE_SERVICE, i, ref rest @ ..] => at(&file.service, i).map(|service| {
            let name = join(package, &service.name);
            let method = match *rest {
                [SERVICE_METHOD, i, ..] => at(&service.method, i),
                _ => None,
            };
            method.map_or(name.clone(), |method| join(&name, &method.name))
        }),
        [FILE_EXTENSION, i, ..] => at(&file.extension, i).map(|field| join(package, &field.name)),
        [] if location == ErrorLocation::Name && !package.is_empty() => Some(package.to_string()),
        _ => None,
    };
    found.unwrap_or_else(|| file.name.clone().unwrap_or_default())
}

fn message_element(message: &DescriptorProto, scope: &str, path: &[i32]) -> String {
    let name = join(scope, &message.name);
    let found = match *path {
        [MESSAGE_FIELD, i, ..] => at(&message.field, i).map(|field| join(&name, &field.name)),
        [MESSAGE_EXTENSION, i, ..] => {
            at(&message.extension, i).map(|field| join(&name, &field.name))
        }
        [MESSAGE_ONEOF, i, ..] => at(&message.oneof_decl, i).map(|oneof| join(&name, &oneof.name)),
        [MESSAGE_NESTED, i, ref rest @ ..] => {
            at(&message.nested_type, i).map(|nested| message_element(nested, &name, rest))
        }
        [MESSAGE_ENUM, i, ref rest @ ..] => {
            at(&message.enum_type, i).map(|item| enum_element(item, &name, rest))
        }
        _ => None,
    };
    found.unwrap_or(name)
}

/// Values of enums are in the scope of the enum.
fn enum_element(item: &EnumDescriptorProto, scope: &str, path: &[i32]) -> String {
    let value = match *path {
        [ENUM_VALUE, i, ..] => at(&item.value, i),
        _ => None,
    };
    match value {
        Some(value) => join(scope, &value.name),
        None => join(scope, &item.name),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn names_have_the_scope_of_their_parents() {
        // Arrange
        let source = b"syntax = \"proto3\"; package p; message M { message N { int32 f = 1; } \
                       enum E { V = 0; } oneof o { int32 x = 1; } } service S { rpc R(M) returns \
                       (M); }";
        let mut file = protoc_rs::parser::parse_file(source).file;
        file.name = Some("a.proto".to_string());
        let cases: [(&[i32], &str); 9] = [
            (&[4, 0], "p.M"),
            (&[4, 0, 3, 0, 2, 0], "p.M.N.f"),
            (&[4, 0, 4, 0], "p.M.E"),
            (&[4, 0, 4, 0, 2, 0], "p.M.V"),
            (&[4, 0, 8, 0], "p.M.o"),
            (&[4, 0, 7, 999, 0], "p.M"),
            (&[6, 0, 2, 0], "p.S.R"),
            (&[8, 999, 0], "a.proto"),
            (&[], "a.proto"),
        ];

        for (path, expected) in cases {
            // Act
            let name = element_name(&file, path, ErrorLocation::Other);

            // Assert
            assert_eq!(name, expected, "{path:?}");
        }
    }
}
