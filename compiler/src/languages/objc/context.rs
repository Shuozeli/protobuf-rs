//! What all parts of a generated file need.

use crate::analyzer::pool::{DescriptorPool, FileId};
use crate::languages::objc::comments::Comments;
use crate::languages::objc::names::Names;
use crate::languages::objc::options::Options;

pub struct Context<'a> {
    pub pool: &'a DescriptorPool,
    pub options: &'a Options,
    pub names: &'a Names<'a>,
    pub comments: Comments<'a>,
}

impl<'a> Context<'a> {
    pub fn new(options: &'a Options, names: &'a Names<'a>, file: FileId) -> Self {
        let pool = names.pool();
        Self {
            pool,
            options,
            names,
            comments: Comments::new(&pool[file], !options.strip_nonfunctional),
        }
    }

    /// Attribute for an element, if its own option says that it is
    /// deprecated.
    pub fn deprecated_attribute(
        &self,
        option: Option<bool>,
        full_name: &str,
        file: FileId,
    ) -> String {
        if option != Some(true) {
            return String::new();
        }
        let file = &self.pool[file].name;
        format!("GPB_DEPRECATED_MSG(\"{full_name} is deprecated (see {file}).\")")
    }

    /// Like [`Self::deprecated_attribute`], but also for elements of files
    /// that are deprecated as a whole.
    pub fn inherited_deprecated_attribute(
        &self,
        option: Option<bool>,
        full_name: &str,
        file: FileId,
    ) -> String {
        let own = self.deprecated_attribute(option, full_name, file);
        let file = &self.pool[file];
        let file_options = file.settings.options.as_ref();
        if !own.is_empty() || file_options.and_then(|options| options.deprecated) != Some(true) {
            return own;
        }
        format!("GPB_DEPRECATED_MSG(\"{} is deprecated.\")", file.name)
    }
}

/// A symbol for a class in C code that does not initialize the class.
pub fn class_reference(name: &str) -> String {
    format!("GPBObjCClass({name})")
}

/// Declares the symbol of [`class_reference`].
pub fn class_reference_declaration(name: &str) -> String {
    format!("GPBObjCClassDeclaration({name});")
}
