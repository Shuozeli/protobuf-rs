//! Names of the classes for files and types.

use crate::analyzer::pool::{DescriptorPool, Element, EnumId, FileId, MessageId, ServiceId};
use crate::generator::strip_proto;
use std::cell::RefCell;
use std::collections::HashMap;

use crate::languages::java::features;
use crate::languages::java::names::underscores_to_camel_case;

/// Finds the names of classes in all files of a pool.
pub struct ClassNames<'a> {
    pool: &'a DescriptorPool,
    /// Names of the classes for files, without the package.
    file_classes: RefCell<HashMap<FileId, String>>,
}

/// Whether the name of a type or service in the file fulfills a condition.
pub fn any_type_name(
    pool: &DescriptorPool,
    file: FileId,
    condition: impl Fn(&str) -> bool,
) -> bool {
    pool.elements(file)
        .into_iter()
        .any(|element| match element {
            Element::Message(id) => condition(&pool[id].name),
            Element::Enum(id) => condition(&pool[id].name),
            Element::Service(id) => condition(&pool[id].name),
            _ => false,
        })
}

fn join(package: &str, name: &str) -> String {
    if package.is_empty() {
        name.to_string()
    } else {
        format!("{package}.{name}")
    }
}

impl<'a> ClassNames<'a> {
    pub fn new(pool: &'a DescriptorPool) -> Self {
        Self {
            pool,
            file_classes: RefCell::default(),
        }
    }

    /// The Java package of a file.
    pub fn package(&self, file: FileId) -> &'a str {
        let file = &self.pool[file];
        let options = file.settings.options.as_ref();
        let package = options.and_then(|options| options.java_package.as_ref());
        package.unwrap_or(&file.package)
    }

    /// Name of the class for a file, without the package.
    pub fn file_class(&self, file: FileId) -> String {
        if let Some(name) = self.file_classes.borrow().get(&file) {
            return name.clone();
        }
        let name = self.find_file_class(file);
        self.file_classes.borrow_mut().insert(file, name.clone());
        name
    }

    fn find_file_class(&self, id: FileId) -> String {
        let file = &self.pool[id];
        let options = file.settings.options.as_ref();
        if let Some(name) = options.and_then(|options| options.java_outer_classname.as_ref()) {
            return name.clone();
        }
        let base_name = file.name.rsplit('/').next().unwrap_or(&file.name);
        let mut name = underscores_to_camel_case(strip_proto(base_name), true);
        if !features::uses_old_outer_classname(self.pool, id) {
            name.push_str("Proto");
        } else if any_type_name(self.pool, id, |other| other == name) {
            name.push_str("OuterClass");
        }
        name
    }

    /// Name of the class for a file, with the package.
    pub fn file(&self, file: FileId) -> String {
        join(self.package(file), &self.file_class(file))
    }

    pub fn is_nested_in_file_class(&self, file: FileId, element: Element) -> bool {
        features::is_nested_in_file_class(self.pool, file, element)
    }

    fn type_class(&self, file: FileId, element: Element, full_name: &str) -> String {
        let name = self.without_package(file, full_name);
        if self.is_nested_in_file_class(file, element) {
            format!("{}.{name}", self.file(file))
        } else {
            join(self.package(file), name)
        }
    }

    fn without_package<'n>(&self, file: FileId, full_name: &'n str) -> &'n str {
        let package = &self.pool[file].package;
        let name = full_name.strip_prefix(package.as_str());
        name.map_or(full_name, |name| name.trim_start_matches('.'))
    }

    /// Name of the class for a message, with the package.
    pub fn message(&self, id: MessageId) -> String {
        let message = &self.pool[id];
        self.type_class(message.file, Element::Message(id), &message.full_name)
    }

    /// Name of the class for an enum, with the package.
    pub fn enumeration(&self, id: EnumId) -> String {
        let node = &self.pool[id];
        self.type_class(node.file, Element::Enum(id), &node.full_name)
    }

    /// Name of the class for a service, with the package.
    pub fn service(&self, id: ServiceId) -> String {
        let node = &self.pool[id];
        self.type_class(node.file, Element::Service(id), &node.full_name)
    }

    /// Whether a message gets a file of its own.
    pub fn message_has_own_file(&self, id: MessageId) -> bool {
        let message = &self.pool[id];
        message.containing_type.is_none()
            && !self.is_nested_in_file_class(message.file, Element::Message(id))
    }

    /// Whether an enum gets a file of its own.
    pub fn enum_has_own_file(&self, id: EnumId) -> bool {
        let node = &self.pool[id];
        node.containing_type.is_none()
            && !self.is_nested_in_file_class(node.file, Element::Enum(id))
    }

    /// Whether a service gets a file of its own.
    pub fn service_has_own_file(&self, id: ServiceId) -> bool {
        !self.is_nested_in_file_class(self.pool[id].file, Element::Service(id))
    }

    /// Name of the Kotlin object for a message without its package.
    fn kotlin_object_in_package(&self, id: MessageId) -> String {
        let mut name = format!("{}Kt", self.pool[id].name);
        let mut parent = self.pool[id].containing_type;
        while let Some(message) = parent {
            name = format!("{}Kt.{name}", self.pool[message].name);
            parent = self.pool[message].containing_type;
        }
        name
    }

    /// Name of the Kotlin object for a message.
    pub fn kotlin_object(&self, id: MessageId) -> String {
        let package = self.package(self.pool[id].file);
        join(package, &self.kotlin_object_in_package(id))
    }

    /// Name of the Kotlin object for a message, with the package in quotes.
    pub fn quoted_kotlin_object(&self, id: MessageId) -> String {
        let name = self.kotlin_object_in_package(id);
        match self.package(self.pool[id].file) {
            "" => name,
            package => format!("`{package}`.{name}"),
        }
    }
}
