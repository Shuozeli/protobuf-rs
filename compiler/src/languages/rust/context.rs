//! What the parts of the generator need to know about a file.

use crate::analyzer::pool::{DescriptorPool, FileId};
use crate::generator::Request;
use crate::languages::rust::annotations::Annotations;
use crate::languages::rust::cpp_names::CppStringTypes;
use crate::languages::rust::message_cycles::MessageCycles;
use crate::languages::rust::names::safe_name;
use crate::languages::rust::options::{Kernel, Options};
use crate::schema::AnnotationSemantic;
use std::cell::RefCell;
use std::collections::HashMap;

/// A file and the crate it is generated into.
pub struct FileContext<'a> {
    pub pool: &'a DescriptorPool,
    pub options: &'a Options,
    pub file: FileId,
    /// All files that are generated into the same crate.
    pub crate_files: &'a [FileId],
    crate_names: &'a HashMap<String, String>,
    pub cycles: MessageCycles,
    pub string_types: CppStringTypes,
    pub annotations: Annotations,
    /// The first file of another crate whose name is not known.
    unknown_crate: RefCell<Option<FileId>>,
}

impl<'a> FileContext<'a> {
    pub fn new(
        request: &Request<'a>,
        options: &'a Options,
        crate_names: &'a HashMap<String, String>,
        file: FileId,
    ) -> Self {
        Self {
            pool: request.pool,
            options,
            file,
            crate_files: request.files,
            crate_names,
            cycles: MessageCycles::new(request.pool, file),
            string_types: CppStringTypes::new(),
            annotations: Annotations::new(options.annotate_code),
            unknown_crate: RefCell::default(),
        }
    }

    pub fn is_upb(&self) -> bool {
        self.options.kernel == Kernel::Upb
    }

    pub fn is_cpp(&self) -> bool {
        self.options.kernel == Kernel::Cpp
    }

    pub fn is_in_current_crate(&self, file: FileId) -> bool {
        self.crate_files.contains(&file)
    }

    /// Notes that the crate of an imported file has to be known.
    pub fn require_crate(&self, file: FileId) {
        let is_known = self.crate_names.contains_key(&self.pool[file].name);
        if !is_known && !self.options.strip_nonfunctional_codegen {
            self.unknown_crate.borrow_mut().get_or_insert(file);
        }
    }

    /// Path of the crate of an imported file.
    pub fn crate_path(&self, file: FileId) -> String {
        self.require_crate(file);
        let name = match self.options.strip_nonfunctional_codegen {
            true => "test",
            false => self
                .crate_names
                .get(&self.pool[file].name)
                .map_or("", String::as_str),
        };
        let name = safe_name(name);
        match name.starts_with("crate::") {
            true => name,
            false => format!("::{name}"),
        }
    }

    /// An error if the crate of a file was needed, but is not known.
    pub fn check_crate_names(&self) -> Result<(), String> {
        match *self.unknown_crate.borrow() {
            None => Ok(()),
            Some(file) => Err(format!(
                "Path {} not found in crate mapping. Generate it together with this file or \
                 name its crate in the file given with 'crate_mapping='.",
                self.pool[file].name
            )),
        }
    }

    /// Marks the name of an element, if annotations are wanted.
    pub fn annotated(&self, name: &str, path: &[i32]) -> String {
        self.annotations.mark(name, path, None)
    }

    pub fn annotated_setter(&self, name: &str, path: &[i32]) -> String {
        self.annotations
            .mark(name, path, Some(AnnotationSemantic::Set))
    }
}

/// A place in the modules of the generated code. Paths to other places are
/// relative, because the code need not be at the root of its crate.
#[derive(Clone, Copy)]
pub struct Context<'a> {
    file_context: &'a FileContext<'a>,
    module_depth: usize,
}

impl<'a> std::ops::Deref for Context<'a> {
    type Target = FileContext<'a>;

    fn deref(&self) -> &FileContext<'a> {
        self.file_context
    }
}

impl<'a> Context<'a> {
    /// The module of the file.
    pub fn new(file_context: &'a FileContext<'a>) -> Self {
        Self {
            file_context,
            module_depth: 1,
        }
    }

    pub fn in_nested_module(self) -> Self {
        Self {
            module_depth: self.module_depth + 1,
            ..self
        }
    }

    /// Path to the root of the generated code, such as `super::super::`.
    pub fn root_path(&self) -> String {
        "super::".repeat(self.module_depth)
    }
}
