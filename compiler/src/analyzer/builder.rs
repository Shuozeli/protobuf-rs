//! Turns parsed files into linked descriptors, checking every rule `protoc`
//! checks.

mod inherit;
mod link;
mod options;
mod validate;

use crate::parser::number_format::c_unescape;
use crate::parser::ErrorLocation;
use crate::schema::*;
use std::collections::{HashMap, HashSet};
use std::sync::Arc;

use crate::analyzer::builtin;
use crate::analyzer::features::{self, FeatureResolver};
use crate::analyzer::names;
use crate::analyzer::pool::*;
use crate::analyzer::problem::{FileDatabase, Place, Problem, Severity};
pub(crate) use options::ElementOptions;
use options::PendingOptions;

const MAX_PROBLEMS: usize = 1000;
const MAX_PACKAGE_DEPTH: usize = 100;
const MAX_PACKAGE_NAME_LENGTH: usize = 511;
const MAX_FIELDS_PER_MESSAGE: usize = 65535;
const MAX_NAME_LENGTH: usize = 65535;
const MAX_MESSAGE_NESTING: usize = 32;

/// Which extensions to check against the declarations of their range.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExtensionDeclarations {
    Ignore,
    /// All except those of messages in `google/protobuf/descriptor.proto`.
    CheckCustom,
    CheckAll,
}

/// Which optional checks to make.
#[derive(Debug, Clone, Copy)]
pub struct BuildConfig {
    pub extension_declarations: ExtensionDeclarations,
    /// Check the features `enforce_naming_style`, `default_symbol_visibility`
    /// and `enforce_proto_limits`. They are only known for source files.
    pub enforce_naming_style: bool,
    pub enforce_visibility: bool,
    pub enforce_limits: bool,
    /// Check that options and features exist in the edition of the file.
    pub check_lifetimes: bool,
    /// Check that the option `feature_support` is consistent.
    pub check_feature_support: bool,
    /// Add what this program knows about language features to options and
    /// defaults. Off only while that knowledge itself is being loaded.
    pub(crate) use_builtin_descriptors: bool,
}

impl BuildConfig {
    pub fn new(extension_declarations: ExtensionDeclarations) -> Self {
        Self {
            extension_declarations,
            enforce_naming_style: true,
            enforce_visibility: true,
            enforce_limits: true,
            check_lifetimes: true,
            check_feature_support: true,
            use_builtin_descriptors: true,
        }
    }

    /// For files that have been compiled before and got to a code generator.
    pub fn for_generators() -> Self {
        Self {
            extension_declarations: ExtensionDeclarations::Ignore,
            enforce_naming_style: false,
            enforce_visibility: false,
            enforce_limits: false,
            check_lifetimes: true,
            check_feature_support: false,
            use_builtin_descriptors: true,
        }
    }
}

impl Default for BuildConfig {
    fn default() -> Self {
        Self::new(ExtensionDeclarations::CheckCustom)
    }
}

/// Loads files from a database, with everything they import.
pub struct PoolBuilder<'a> {
    pool: DescriptorPool,
    database: &'a mut dyn FileDatabase,
    config: BuildConfig,
    defaults: Arc<FeatureSetDefaults>,
    /// With how serious an unused import is.
    direct_input_files: HashMap<String, Severity>,
    pending_files: Vec<String>,
    known_bad_files: HashSet<String>,
    known_bad_symbols: HashSet<String>,
    unchecked_lifetimes: Vec<(FileId, Element)>,
}

impl<'a> PoolBuilder<'a> {
    pub fn new(database: &'a mut dyn FileDatabase, config: BuildConfig) -> Self {
        Self::with_pool(DescriptorPool::new(), database, config)
    }

    /// Adds more files to a pool.
    pub fn with_pool(
        pool: DescriptorPool,
        database: &'a mut dyn FileDatabase,
        config: BuildConfig,
    ) -> Self {
        let defaults = if config.use_builtin_descriptors {
            builtin::feature_defaults()
        } else {
            features::core_defaults()
        };
        Self {
            pool,
            database,
            config,
            defaults,
            direct_input_files: HashMap::new(),
            pending_files: Vec::new(),
            known_bad_files: HashSet::new(),
            known_bad_symbols: HashSet::new(),
            unchecked_lifetimes: Vec::new(),
        }
    }

    pub fn pool(&self) -> &DescriptorPool {
        &self.pool
    }

    pub fn into_pool(self) -> DescriptorPool {
        self.pool
    }

    /// Uses other features and defaults than those that `protoc` knows.
    pub fn set_feature_defaults(&mut self, defaults: FeatureSetDefaults) {
        self.defaults = Arc::new(defaults);
    }

    /// Adds a file that is not in the database. Returns `None` when it has
    /// errors.
    pub fn add_file(&mut self, proto: &FileDescriptorProto) -> Option<FileId> {
        let file = self.build_file(proto);
        file.filter(|_| self.check_lifetimes())
    }

    /// Asks for messages about unused imports, and for warnings about
    /// deprecated features, in this file.
    pub fn add_direct_input_file(&mut self, name: &str, unused_import: Severity) {
        self.direct_input_files
            .insert(name.to_string(), unused_import);
    }

    /// Loads a file. Returns `None` when it is missing or has errors, which
    /// are reported to the database.
    pub fn find_file(&mut self, name: &str) -> Option<FileId> {
        if let Some(id) = self.pool.find_file(name) {
            return Some(id);
        }
        let loaded = self.load_file(name, true);
        if !self.check_lifetimes() || !loaded {
            return None;
        }
        self.pool.find_file(name)
    }

    /// Finds a symbol, loading its file when the database can tell which one
    /// that is.
    pub fn find_symbol(&mut self, full_name: &str) -> Option<Symbol> {
        if let Some(symbol) = self.pool.find_symbol(full_name) {
            return Some(symbol);
        }
        let loaded = self.load_symbol(full_name);
        if !self.check_lifetimes() || !loaded {
            return None;
        }
        self.pool.find_symbol(full_name)
    }

    fn load_file(&mut self, name: &str, report_missing: bool) -> bool {
        if self.known_bad_files.contains(name) {
            return false;
        }
        let built = match self.database.find_file(name, report_missing) {
            Some(proto) => self.build_from_database(&proto).is_some(),
            None => false,
        };
        if !built {
            self.known_bad_files.insert(name.to_string());
        }
        built
    }

    fn load_symbol(&mut self, full_name: &str) -> bool {
        if self.known_bad_symbols.contains(full_name) {
            return false;
        }
        let loaded = !self.pool.is_nested_in_known_type(full_name)
            && match self.database.find_file_containing_symbol(full_name) {
                Some(proto) => {
                    let name = proto.name.as_deref().unwrap_or_default();
                    self.pool.find_file(name).is_none()
                        && self.build_from_database(&proto).is_some()
                }
                None => false,
            };
        if !loaded {
            self.known_bad_symbols.insert(full_name.to_string());
        }
        loaded
    }

    fn build_from_database(&mut self, proto: &FileDescriptorProto) -> Option<FileId> {
        let name = proto.name.as_deref().unwrap_or_default();
        if self.known_bad_files.contains(name) {
            return None;
        }
        let result = self.build_file(proto);
        if result.is_none() {
            self.known_bad_files.insert(name.to_string());
        }
        result
    }

    fn build_file(&mut self, proto: &FileDescriptorProto) -> Option<FileId> {
        let name = proto.name.as_deref().unwrap_or_default();
        if let Some(from) = self.pending_files.iter().position(|f| f == name) {
            let mut chain = self.pending_files[from..].join(" -> ");
            chain.push_str(" -> ");
            chain.push_str(name);
            let import = match self.pending_files.get(from + 1) {
                Some(next) => next.clone(),
                None => name.to_string(),
            };
            self.database.report(Problem {
                file: name.to_string(),
                place: Place::Import(import),
                subject: None,
                severity: Severity::Error,
                message: format!("File recursively imports itself: {chain}"),
            });
            return None;
        }
        if proto.package.as_deref().unwrap_or_default().len() > MAX_PACKAGE_NAME_LENGTH {
            self.database.report(Problem {
                file: name.to_string(),
                place: Place::Element(Vec::new(), ErrorLocation::Name),
                subject: None,
                severity: Severity::Error,
                message: "Package name is too long".to_string(),
            });
            return None;
        }

        self.pending_files.push(name.to_string());
        for import in proto.dependency.iter().chain(&proto.option_dependency) {
            if self.pool.find_file(import).is_none() {
                self.load_file(import, false);
            }
        }
        self.pending_files.pop();

        self.pool.add_checkpoint();
        let unchecked = self.unchecked_lifetimes.len();
        let mut builder = FileBuilder::new(self, proto, name);
        let result = builder.build().filter(|_| builder.error_count == 0);
        if result.is_some() {
            self.pool.clear_last_checkpoint();
        } else {
            self.pool.rollback_to_last_checkpoint();
            self.unchecked_lifetimes.truncate(unchecked);
        }
        result
    }

    /// Checks features against the editions they exist in. This waits until
    /// the outermost file is built because it needs complete descriptors.
    fn check_lifetimes(&mut self) -> bool {
        let mut is_ok = true;
        for (file, element) in std::mem::take(&mut self.unchecked_lifetimes) {
            let edition = self.pool[file].edition;
            let problems = features::check_lifetimes(&self.pool, edition, element);
            let name = self.pool[file].name.clone();
            let is_direct = self.direct_input_files.contains_key(&name);
            let path = self.pool.path_of(element);
            is_ok &= !problems
                .iter()
                .any(|(severity, _)| *severity == Severity::Error);
            let is_reported = |severity| severity == Severity::Error || is_direct;
            let problems = problems
                .into_iter()
                .filter(|(severity, _)| is_reported(*severity));
            for (severity, message) in problems {
                self.database.report(Problem {
                    file: name.clone(),
                    place: Place::Element(path.clone(), ErrorLocation::Name),
                    subject: None,
                    severity,
                    message,
                });
            }
        }
        is_ok
    }
}

/// A request to suggest free field numbers for a message.
#[derive(Default)]
struct NumberHint {
    first_reason: Option<Vec<i32>>,
    count: i32,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum LookupMode {
    All,
    Types,
}

/// Builds one file.
struct FileBuilder<'b, 'a> {
    owner: &'b mut PoolBuilder<'a>,
    proto: &'b FileDescriptorProto,
    file_name: String,
    file: FileId,
    edition: Edition,
    resolver: Option<FeatureResolver>,
    error_count: usize,
    warning_count: usize,
    /// Files whose symbols may be used here, except for this file.
    visible_files: HashSet<FileId>,
    /// Files whose options may be used here.
    visible_option_files: HashSet<FileId>,
    unused_imports: Vec<FileId>,
    pending_options: Vec<PendingOptions>,
    number_hints: HashMap<Option<MessageId>, NumberHint>,
    enum_value_names: HashSet<(EnumId, String)>,
    nesting: usize,
    /// A file that has the symbol of the last failed lookup but is not
    /// imported, with the name of the symbol.
    undeclared_import: Option<(FileId, String)>,
    /// What the last failed lookup would have found if inner scopes did not
    /// hide it.
    hidden_name: Option<String>,
}

fn join_scope(scope: &str, name: &str) -> String {
    if scope.is_empty() {
        name.to_string()
    } else {
        format!("{scope}.{name}")
    }
}

fn child_path(parent: &[i32], field: i32, index: usize) -> Vec<i32> {
    let mut path = Vec::with_capacity(parent.len() + 2);
    path.extend_from_slice(parent);
    path.extend([field, index as i32]);
    path
}

fn name_problem(name: &str) -> Option<String> {
    if name.is_empty() {
        return Some("Missing name.".to_string());
    }
    let is_valid = names::is_valid_identifier(name);
    (!is_valid).then(|| format!("\"{name}\" is not a valid identifier."))
}

impl<'b, 'a> FileBuilder<'b, 'a> {
    fn new(owner: &'b mut PoolBuilder<'a>, proto: &'b FileDescriptorProto, name: &str) -> Self {
        let file = File {
            name: name.to_string(),
            package: proto.package.clone().unwrap_or_default(),
            edition: Edition::UNKNOWN,
            dependencies: Vec::new(),
            public_dependencies: Vec::new(),
            weak_dependencies: Vec::new(),
            option_dependencies: proto.option_dependency.clone(),
            messages: Vec::new(),
            enums: Vec::new(),
            services: Vec::new(),
            extensions: Vec::new(),
            settings: Settings::new(None),
            source_code_info: proto.source_code_info.clone(),
            fields_by_number: HashMap::new(),
        };
        let file = file.add_to(&mut owner.pool);
        Self {
            owner,
            proto,
            file_name: name.to_string(),
            file,
            edition: Edition::UNKNOWN,
            resolver: None,
            error_count: 0,
            warning_count: 0,
            visible_files: HashSet::new(),
            visible_option_files: HashSet::new(),
            unused_imports: Vec::new(),
            pending_options: Vec::new(),
            number_hints: HashMap::new(),
            enum_value_names: HashSet::new(),
            nesting: 0,
            undeclared_import: None,
            hidden_name: None,
        }
    }

    fn pool(&self) -> &DescriptorPool {
        &self.owner.pool
    }

    fn pool_mut(&mut self) -> &mut DescriptorPool {
        &mut self.owner.pool
    }

    fn has_errors(&self) -> bool {
        self.error_count > 0
    }

    fn report(&mut self, severity: Severity, place: Place, subject: Option<&str>, message: String) {
        let count = match severity {
            Severity::Error => &mut self.error_count,
            Severity::Warning => &mut self.warning_count,
        };
        *count += 1;
        if *count <= MAX_PROBLEMS {
            self.owner.database.report(Problem {
                file: self.file_name.clone(),
                place,
                subject: subject.map(str::to_string),
                severity,
                message,
            });
        }
    }

    fn error(&mut self, path: &[i32], location: ErrorLocation, message: impl Into<String>) {
        let place = Place::Element(path.to_vec(), location);
        self.report(Severity::Error, place, None, message.into());
    }

    /// Reports an error about something else than the element at `path`.
    fn error_about(
        &mut self,
        subject: &str,
        path: &[i32],
        location: ErrorLocation,
        message: impl Into<String>,
    ) {
        let place = Place::Element(path.to_vec(), location);
        self.report(Severity::Error, place, Some(subject), message.into());
    }

    fn warning(&mut self, path: &[i32], location: ErrorLocation, message: impl Into<String>) {
        let place = Place::Element(path.to_vec(), location);
        self.report(Severity::Warning, place, None, message.into());
    }

    fn import_error(&mut self, name: &str, message: String) {
        let place = Place::Import(name.to_string());
        self.report(Severity::Error, place, None, message);
    }

    fn build(&mut self) -> Option<FileId> {
        let proto = self.proto;
        self.edition = match (proto.edition, proto.syntax.as_deref().unwrap_or_default()) {
            (Some(edition), _) => edition,
            (None, "" | "proto2") => Edition::PROTO2,
            (None, "proto3") => Edition::PROTO3,
            (None, other) => {
                let message = format!("Unrecognized syntax: {other}");
                self.error(&[], ErrorLocation::Other, message);
                Edition::UNKNOWN
            }
        };
        let (file, edition) = (self.file, self.edition);
        let use_builtin = self.owner.config.use_builtin_descriptors;
        self.pool_mut()[file].edition = edition;
        match FeatureResolver::new(edition, &self.owner.defaults, use_builtin) {
            Ok(resolver) => self.resolver = Some(resolver),
            Err(message) => self.error(&[], ErrorLocation::Editions, message),
        }
        if proto.name.is_none() {
            let message = "Missing field: FileDescriptorProto.name.";
            self.error(&[], ErrorLocation::Other, message);
        }
        if self.file_name.contains('\0') {
            let message = format!("\"{}\" contains null character.", self.file_name);
            let name = self.file_name.clone();
            self.error_about(&name, &[], ErrorLocation::Name, message);
            return None;
        }
        if self.pool().find_file(&self.file_name).is_some() {
            let message = "A file with this name is already in the pool.";
            self.error(&[], ErrorLocation::Other, message);
            return None;
        }
        self.pool_mut().add_file_name(file);

        let package = self.pool()[file].package.clone();
        if !package.is_empty() {
            if package.matches('.').count() > MAX_PACKAGE_DEPTH {
                self.error(&[], ErrorLocation::Name, "Exceeds Maximum Package Depth");
                return None;
            }
            self.add_package(&package);
        }

        let missing_option_imports = self.build_imports()?;
        for (i, message) in proto.message_type.iter().enumerate() {
            let id = self.build_message(message, None, vec![4, i as i32]);
            self.pool_mut()[file].messages.push(id);
        }
        for (i, enum_type) in proto.enum_type.iter().enumerate() {
            let id = self.build_enum(enum_type, None, vec![5, i as i32]);
            self.pool_mut()[file].enums.push(id);
        }
        for (i, service) in proto.service.iter().enumerate() {
            let id = self.build_service(service, vec![6, i as i32]);
            self.pool_mut()[file].services.push(id);
        }
        for (i, extension) in proto.extension.iter().enumerate() {
            let id = self.build_field(extension, None, true, i, vec![7, i as i32]);
            self.pool_mut()[file].extensions.push(id);
        }
        let scope = format!("{package}.dummy");
        self.allocate_options(&proto.options, Element::File(file), &scope, vec![8]);

        self.link_file();
        self.suggest_field_numbers();
        if !self.pending_options.is_empty() {
            for name in missing_option_imports {
                self.missing_import_error(&name);
            }
        }
        self.finish();
        Some(file)
    }

    /// Everything that needs a linked file.
    fn finish(&mut self) {
        if !self.has_errors() {
            self.interpret_options();
        }
        let elements = self.pool().elements(self.file);
        if !self.has_errors() {
            for element in &elements {
                self.validate_element(*element);
            }
        }
        if self.has_errors() {
            for id in self.pool()[self.file].messages.clone() {
                self.detect_map_conflicts(id);
            }
        }
        let unused_import = self.owner.direct_input_files.get(&self.file_name).copied();
        if let Some(severity) = unused_import.filter(|_| !self.has_errors()) {
            for id in std::mem::take(&mut self.unused_imports) {
                let name = self.pool()[id].name.clone();
                let message = format!("Import {name} is unused.");
                self.report(severity, Place::Import(name), None, message);
            }
        }
        if self.owner.config.check_lifetimes && !self.has_errors() {
            let file = self.file;
            let unchecked = elements.iter().map(|element| (file, *element));
            self.owner.unchecked_lifetimes.extend(unchecked);
        }
        let config = self.owner.config;
        if config.enforce_naming_style && !self.has_errors() {
            for element in &elements {
                self.validate_naming_style(*element);
            }
        }
        if config.enforce_limits && !self.has_errors() {
            for element in &elements {
                self.validate_limits(*element);
            }
        }
        if config.enforce_visibility && !self.has_errors() {
            self.validate_visibility(&elements);
        }
    }

    /// Links the imports. Returns the missing files that are only imported
    /// for options, or `None` when the file imports itself.
    fn build_imports(&mut self) -> Option<Vec<String>> {
        let proto = self.proto;
        let is_direct = self.owner.direct_input_files.contains_key(&self.file_name);
        let import_count = proto.dependency.len();
        let mut seen = HashSet::new();
        let mut missing_option_imports = Vec::new();
        let mut dependencies: Vec<Option<FileId>> = Vec::new();
        let mut option_dependencies = Vec::new();
        let names = proto.dependency.iter().chain(&proto.option_dependency);
        for (i, name) in names.enumerate() {
            if !seen.insert(name) {
                self.import_error(name, format!("Import \"{name}\" was listed twice."));
            }
            let found = self.pool().find_file(name);
            match found {
                Some(id) if id == self.file => return None,
                Some(id) => {
                    if is_direct
                        && self.pool()[id].public_dependencies.is_empty()
                        && !self.unused_imports.contains(&id)
                    {
                        self.unused_imports.push(id);
                    }
                }
                None if i >= import_count => missing_option_imports.push(name.clone()),
                None => self.missing_import_error(name),
            }
            if i >= import_count {
                option_dependencies.extend(found);
            } else {
                dependencies.push(found);
            }
        }

        let file = self.file;
        for index in &proto.public_dependency {
            match usize::try_from(*index)
                .ok()
                .and_then(|i| dependencies.get(i))
            {
                Some(dependency) => {
                    self.pool_mut()[file].public_dependencies.push(*index);
                    self.unused_imports.retain(|id| Some(*id) != *dependency);
                }
                None => {
                    let message = "Invalid public dependency index.";
                    self.error(&[], ErrorLocation::Other, message);
                }
            }
        }
        for id in dependencies.iter().flatten() {
            let mut visible = std::mem::take(&mut self.visible_files);
            self.collect_public_imports(*id, &mut visible);
            self.visible_files = visible;
        }
        for id in option_dependencies {
            let mut visible = std::mem::take(&mut self.visible_option_files);
            self.collect_public_imports(id, &mut visible);
            self.visible_option_files = visible;
        }
        for index in &proto.weak_dependency {
            if usize::try_from(*index).is_ok_and(|i| i < dependencies.len()) {
                self.pool_mut()[file].weak_dependencies.push(*index);
            } else {
                let message = "Invalid weak dependency index.";
                self.error(&[], ErrorLocation::Other, message);
            }
        }
        self.pool_mut()[file].dependencies = dependencies.into_iter().flatten().collect();
        Some(missing_option_imports)
    }

    fn missing_import_error(&mut self, name: &str) {
        let problem = if self.owner.database.has_files() {
            "was not found or had errors"
        } else {
            "has not been loaded"
        };
        self.import_error(name, format!("Import \"{name}\" {problem}."));
    }

    fn collect_public_imports(&self, file: FileId, out: &mut HashSet<FileId>) {
        let mut queue = vec![file];
        while let Some(id) = queue.pop() {
            if out.insert(id) {
                let node = &self.pool()[id];
                let public = node.public_dependencies.iter();
                queue.extend(public.map(|i| node.dependencies[*i as usize]));
            }
        }
    }

    // Symbols.

    fn validate_name(&mut self, name: &str, path: &[i32]) {
        if let Some(message) = name_problem(name) {
            self.error(path, ErrorLocation::Name, message);
        }
    }

    fn check_name_length(&mut self, full_name: &str, path: &[i32]) {
        if full_name.len() > MAX_NAME_LENGTH {
            self.error(path, ErrorLocation::Name, "Name too long.");
        }
    }

    fn add_package(&mut self, name: &str) {
        if name.contains('\0') {
            let message = format!("\"{name}\" contains null character.");
            self.error_about(name, &[], ErrorLocation::Name, message);
            return;
        }
        match self.pool().find_symbol(name) {
            None => {
                let symbol = Symbol::Package(self.file);
                self.pool_mut().add_symbol(name, symbol);
                let last = match name.rsplit_once('.') {
                    None => name,
                    Some((parent, last)) => {
                        self.add_package(parent);
                        last
                    }
                };
                if let Some(message) = name_problem(last) {
                    self.error_about(name, &[], ErrorLocation::Name, message);
                }
            }
            Some(Symbol::Package(_)) => {}
            Some(other) => {
                let pool = self.pool();
                let file = &pool[pool.file_of(other)].name;
                let message = format!(
                    "\"{name}\" is already defined (as something other than a package) in file \
                     \"{file}\"."
                );
                self.error_about(name, &[], ErrorLocation::Name, message);
            }
        }
    }

    fn add_symbol(&mut self, full_name: &str, path: &[i32], symbol: Symbol) -> bool {
        if full_name.contains('\0') {
            let message = format!("\"{full_name}\" contains null character.");
            self.error(path, ErrorLocation::Name, message);
            return false;
        }
        if self.pool_mut().add_symbol(full_name, symbol) {
            return true;
        }
        let pool = self.pool();
        let other = pool.find_symbol(full_name).map(|s| pool.file_of(s));
        let message = match (other, full_name.rsplit_once('.')) {
            (Some(other), _) if other != self.file => {
                let file = &pool[other].name;
                format!("\"{full_name}\" is already defined in file \"{file}\".")
            }
            (_, Some((scope, name))) => {
                format!("\"{name}\" is already defined in \"{scope}\".")
            }
            (_, None) => format!("\"{full_name}\" is already defined."),
        };
        self.error(path, ErrorLocation::Name, message);
        false
    }

    /// Finds a symbol in any file, marking the import it comes from as used.
    fn find_symbol_in_any_file(&mut self, name: &str) -> Option<Symbol> {
        let mut found = self.pool().find_symbol(name);
        if found.is_none() && self.owner.load_symbol(name) {
            found = self.pool().find_symbol(name);
        }
        let symbol = found?;
        if !symbol.is_package() {
            let file = self.pool().file_of(symbol);
            self.unused_imports.retain(|id| *id != file);
        }
        Some(symbol)
    }

    fn find_symbol(&mut self, name: &str) -> Option<Symbol> {
        let symbol = self.find_symbol_in_any_file(name)?;
        let file = self.pool().file_of(symbol);
        let is_visible = file == self.file
            || self.visible_files.contains(&file)
            || (self.visible_option_files.contains(&file) && matches!(symbol, Symbol::Field(_)));
        if is_visible || (symbol.is_package() && self.is_package_visible(name)) {
            return Some(symbol);
        }
        self.undeclared_import = Some((file, name.to_string()));
        None
    }

    fn is_package_visible(&self, name: &str) -> bool {
        let is_in_package = |file: FileId| {
            let rest = self.pool()[file].package.strip_prefix(name);
            rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
        };
        is_in_package(self.file)
            || self.visible_files.iter().any(|id| is_in_package(*id))
            || self
                .visible_option_files
                .iter()
                .any(|id| is_in_package(*id))
    }

    /// Resolves a name the way C++ does: the innermost scope that has the
    /// first part of the name wins.
    fn lookup_symbol(&mut self, name: &str, scope: &str, mode: LookupMode) -> Option<Symbol> {
        self.undeclared_import = None;
        self.hidden_name = None;
        if let Some(absolute) = name.strip_prefix('.') {
            return self.find_symbol(absolute);
        }
        let first_part = name.split('.').next().unwrap_or(name);
        let mut scope = scope;
        while let Some((outer, _)) = scope.rsplit_once('.') {
            scope = outer;
            let Some(symbol) = self.find_symbol(&format!("{scope}.{first_part}")) else {
                continue;
            };
            if first_part.len() < name.len() {
                if symbol.is_aggregate() {
                    let full_name = format!("{scope}.{name}");
                    let result = self.find_symbol(&full_name);
                    if result.is_none() {
                        self.hidden_name = Some(full_name);
                    }
                    return result;
                }
            } else if mode == LookupMode::All || symbol.is_type() {
                return Some(symbol);
            }
        }
        self.find_symbol(name)
    }

    /// Reports a failed `lookup_symbol`.
    fn not_defined_error(&mut self, path: &[i32], location: ErrorLocation, name: &str) {
        if self.undeclared_import.is_none() && self.hidden_name.is_none() {
            self.error(path, location, format!("\"{name}\" is not defined."));
        }
        if let Some((file, symbol)) = self.undeclared_import.clone() {
            let message = format!(
                "\"{symbol}\" seems to be defined in \"{}\", which is not imported by \"{}\".  \
                 To use it here, please add the necessary import.",
                self.pool()[file].name,
                self.file_name
            );
            self.error(path, location, message);
        }
        if let Some(hidden) = self.hidden_name.clone() {
            let message = format!(
                "\"{name}\" is resolved to \"{hidden}\", which is not defined. The innermost \
                 scope is searched first in name resolution. Consider using a leading '.'(i.e., \
                 \".{name}\") to start from the outermost scope."
            );
            self.error(path, location, message);
        }
    }

    /// Stores the options of an element, to be interpreted once the file is
    /// linked.
    fn allocate_options<O: ElementOptions>(
        &mut self,
        options: &Option<O>,
        element: Element,
        scope: &str,
        path: Vec<i32>,
    ) {
        let Some(options) = options else {
            return;
        };
        let mut options = options.clone();
        let uninterpreted = std::mem::take(options.uninterpreted_option_mut());
        let mut name_parts = uninterpreted.iter().flat_map(|option| &option.name);
        if name_parts.any(|part| part.name_part.is_none()) {
            let message = "Uninterpreted option is missing name or value.";
            self.error(&path, ErrorLocation::OptionName, message.to_string());
            return;
        }
        if !options.unknown_fields_mut().is_empty() {
            self.mark_extension_files_used(O::FULL_NAME, options.unknown_fields_mut());
            if self.owner.config.use_builtin_descriptors {
                options = builtin::with_known_extensions(options);
            }
        }
        O::settings_mut(self.pool_mut(), element).options = Some(options);
        if !uninterpreted.is_empty() {
            self.pending_options.push(PendingOptions {
                element,
                scope: scope.to_string(),
                path,
                uninterpreted,
            });
        }
    }

    fn mark_extension_files_used(&mut self, options_name: &str, fields: &UnknownFieldSet) {
        let Some(message) = self.pool().find_message(options_name) else {
            return;
        };
        for field in &fields.fields {
            let pool = self.pool();
            let Some(id) = pool.find_extension_by_number(message, field.number as i32) else {
                continue;
            };
            let file = pool[id].file;
            self.unused_imports.retain(|import| *import != file);
        }
    }

    fn request_number_hint(&mut self, message: Option<MessageId>, path: &[i32], count: i64) {
        let clamp = |n: i64| n.clamp(0, i64::from(MAX_FIELD_NUMBER));
        let hint = self.number_hints.entry(message).or_default();
        hint.count = clamp(i64::from(hint.count) + clamp(count)) as i32;
        if hint.first_reason.is_none() {
            hint.first_reason = Some(path.to_vec());
        }
    }

    fn request_number_range_hint(&mut self, message: MessageId, path: &[i32], range: (i32, i32)) {
        let clamp = |n: i32| i64::from(n.clamp(0, MAX_FIELD_NUMBER));
        self.request_number_hint(Some(message), path, clamp(range.1) - clamp(range.0));
    }

    // Elements.

    fn scope_name(&self, parent: Option<MessageId>) -> &str {
        match parent {
            Some(id) => &self.pool()[id].full_name,
            None => &self.pool()[self.file].package,
        }
    }

    fn build_message(
        &mut self,
        proto: &DescriptorProto,
        parent: Option<MessageId>,
        path: Vec<i32>,
    ) -> MessageId {
        let name = proto.name.clone().unwrap_or_default();
        let full_name = join_scope(self.scope_name(parent), &name);
        self.check_name_length(&full_name, &path);
        self.validate_name(&name, &path);
        let in_sequence = |(i, field): &(usize, &FieldDescriptorProto)| {
            field.number == Some(*i as i32 + 1) && *i < MAX_FIELDS_PER_MESSAGE
        };
        let sequential = proto.field.iter().enumerate().take_while(in_sequence);
        let message = Message {
            name,
            full_name: full_name.clone(),
            file: self.file,
            containing_type: parent,
            path: path.clone(),
            fields: Vec::new(),
            oneofs: Vec::new(),
            nested: Vec::new(),
            enums: Vec::new(),
            extensions: Vec::new(),
            extension_ranges: Vec::new(),
            reserved_ranges: Vec::new(),
            reserved_names: proto.reserved_name.clone(),
            visibility: proto.visibility.unwrap_or(Visibility::Unset),
            settings: Settings::new(None),
            sequential_field_limit: sequential.count() as i32,
        };
        let id = message.add_to(self.pool_mut());

        for (i, oneof) in proto.oneof_decl.iter().enumerate() {
            let child = self.build_oneof(oneof, id, i, child_path(&path, 8, i));
            self.pool_mut()[id].oneofs.push(child);
        }
        for (i, field) in proto.field.iter().enumerate() {
            let child = self.build_field(field, Some(id), false, i, child_path(&path, 2, i));
            self.pool_mut()[id].fields.push(child);
        }
        for (i, enum_type) in proto.enum_type.iter().enumerate() {
            let child = self.build_enum(enum_type, Some(id), child_path(&path, 4, i));
            self.pool_mut()[id].enums.push(child);
        }
        for (i, range) in proto.extension_range.iter().enumerate() {
            self.build_extension_range(range, id, i, child_path(&path, 5, i));
        }
        for (i, extension) in proto.extension.iter().enumerate() {
            let child = self.build_field(extension, Some(id), true, i, child_path(&path, 6, i));
            self.pool_mut()[id].extensions.push(child);
        }
        for (i, range) in proto.reserved_range.iter().enumerate() {
            self.build_reserved_range(range, id, &child_path(&path, 9, i));
        }
        let options_path = [path.as_slice(), &[7]].concat();
        self.allocate_options(
            &proto.options,
            Element::Message(id),
            &full_name,
            options_path,
        );

        if self.nesting + 1 >= MAX_MESSAGE_NESTING {
            let message = "Reached maximum recursion limit for nested messages.";
            self.error(&path, ErrorLocation::Other, message);
            return id;
        }
        self.nesting += 1;
        for (i, nested) in proto.nested_type.iter().enumerate() {
            let child = self.build_message(nested, Some(id), child_path(&path, 3, i));
            self.pool_mut()[id].nested.push(child);
        }
        self.nesting -= 1;

        for name in &proto.reserved_name {
            if name.len() > MAX_NAME_LENGTH {
                self.error(&path, ErrorLocation::Name, "Reserved name too long.");
            }
        }
        self.add_symbol(&full_name, &path, Symbol::Message(id));
        self.check_message_numbers(id, &path);
        id
    }

    /// Checks fields, extension ranges and reservations against each other.
    fn check_message_numbers(&mut self, id: MessageId, path: &[i32]) {
        let node = self.pool()[id].clone();
        let reserved = &node.reserved_ranges;
        for (i, (start1, end1)) in reserved.iter().enumerate() {
            for (start2, end2) in &reserved[i + 1..] {
                if end1 > start2 && end2 > start1 {
                    let message = format!(
                        "Reserved range {start2} to {} overlaps with already-defined range \
                         {start1} to {}.",
                        end2.wrapping_sub(1),
                        end1.wrapping_sub(1)
                    );
                    self.error(&child_path(path, 9, i), ErrorLocation::Number, message);
                }
            }
        }
        let mut reserved_names = HashSet::new();
        for name in &node.reserved_names {
            if !reserved_names.insert(name) {
                let message = format!("Field name \"{name}\" is reserved multiple times.");
                self.error_about(name, path, ErrorLocation::Name, message);
            }
        }
        if node.fields.len() > MAX_FIELDS_PER_MESSAGE {
            let message = format!(
                "{} fields in {} exceeds the limit of {MAX_FIELDS_PER_MESSAGE}",
                node.fields.len(),
                node.full_name
            );
            self.error(path, ErrorLocation::Type, message);
        }
        for (i, field) in node.fields.iter().enumerate() {
            let field = self.pool()[*field].clone();
            let (name, number, subject) = (field.name, field.number, field.full_name);
            for (j, range) in node.extension_ranges.iter().enumerate() {
                if range.start <= number && number < range.end {
                    let range_path = child_path(path, 5, j);
                    self.request_number_hint(Some(id), &range_path, 1);
                    let message = format!(
                        "Extension range {} to {} includes field \"{name}\" ({number}).",
                        range.start,
                        range.end - 1
                    );
                    self.error_about(&subject, &range_path, ErrorLocation::Number, message);
                }
            }
            for (j, (start, end)) in reserved.iter().enumerate() {
                if *start <= number && number < *end {
                    let range_path = child_path(path, 9, j);
                    self.request_number_hint(Some(id), &range_path, 1);
                    let message = format!("Field \"{name}\" uses reserved number {number}.");
                    self.error_about(&subject, &range_path, ErrorLocation::Number, message);
                }
            }
            if reserved_names.contains(&name) {
                let message = format!("Field name \"{name}\" is reserved.");
                self.error(&child_path(path, 2, i), ErrorLocation::Name, message);
            }
        }
        for (i, range1) in node.extension_ranges.iter().enumerate() {
            let range_path = child_path(path, 5, i);
            for (start, end) in reserved {
                if range1.end > *start && *end > range1.start {
                    let message = format!(
                        "Extension range {} to {} overlaps with reserved range {start} to {}.",
                        range1.start,
                        range1.end.wrapping_sub(1),
                        end.wrapping_sub(1)
                    );
                    self.error(&range_path, ErrorLocation::Number, message);
                }
            }
            for range2 in &node.extension_ranges[i + 1..] {
                if range1.end > range2.start && range2.end > range1.start {
                    let message = format!(
                        "Extension range {} to {} overlaps with already-defined range {} to {}.",
                        range2.start,
                        range2.end.wrapping_sub(1),
                        range1.start,
                        range1.end.wrapping_sub(1)
                    );
                    self.error(&range_path, ErrorLocation::Number, message);
                }
            }
        }
    }

    fn build_field(
        &mut self,
        proto: &FieldDescriptorProto,
        parent: Option<MessageId>,
        is_extension: bool,
        index: usize,
        path: Vec<i32>,
    ) -> FieldId {
        let name = proto.name.clone().unwrap_or_default();
        let full_name = join_scope(self.scope_name(parent), &name);
        self.check_name_length(&full_name, &path);
        self.validate_name(&name, &path);
        let proto3_optional = proto.proto3_optional == Some(true);
        if proto3_optional && self.edition != Edition::PROTO3 {
            let message = format!(
                "The [proto3_optional=true] option may only be set on proto3fields, not \
                 {full_name}"
            );
            self.error(&path, ErrorLocation::Type, message);
        }
        let label = proto.label.unwrap_or(FieldLabel::Optional);
        if label == FieldLabel::Required && is_extension {
            let message = format!("The extension {full_name} cannot be required.");
            self.error(&path, ErrorLocation::Type, message);
        }
        let mut has_default_value = proto.default_value.is_some();
        if has_default_value && label == FieldLabel::Repeated {
            let message = "Repeated fields can't have default values.";
            self.error(&path, ErrorLocation::DefaultValue, message);
        }
        let default_value = match (proto.r#type, &proto.default_value) {
            (None, _) => DefaultValue::Unset,
            (Some(field_type), None) => implicit_default(field_type),
            (Some(field_type), Some(text)) => match parse_default(field_type, text) {
                Ok(value) => value,
                Err(message) => {
                    self.error(&path, ErrorLocation::DefaultValue, message);
                    has_default_value &= value_kind(field_type) != ValueKind::Message;
                    DefaultValue::Unset
                }
            },
        };
        let number = proto.number.unwrap_or(0);
        if number <= 0 {
            self.request_number_hint(parent, &path, 1);
            let message = "Field numbers must be positive integers.";
            self.error(&path, ErrorLocation::Number, message);
        } else if !is_extension && number > MAX_FIELD_NUMBER {
            self.request_number_hint(parent, &path, 1);
            let message = format!("Field numbers cannot be greater than {MAX_FIELD_NUMBER}.");
            self.error(&path, ErrorLocation::Number, message);
        }
        let containing_oneof = self.check_field_scope(proto, parent, is_extension, &path);

        let field = Field {
            json_name: match &proto.json_name {
                Some(json_name) => json_name.clone(),
                None => names::to_json_name(&name),
            },
            name,
            full_name: full_name.clone(),
            has_json_name: proto.json_name.is_some(),
            file: self.file,
            index,
            path: path.clone(),
            number,
            label,
            field_type: proto.r#type,
            is_extension,
            proto3_optional,
            containing_type: parent.filter(|_| !is_extension),
            extension_scope: parent.filter(|_| is_extension),
            containing_oneof,
            message_type: None,
            enum_type: None,
            has_default_value,
            default_value,
            settings: Settings::new(None),
            legacy_ctype: None,
            declared_label: proto.label,
            declared_type: proto.r#type,
        };
        let id = field.add_to(self.pool_mut());
        let options_path = [path.as_slice(), &[8]].concat();
        self.allocate_options(&proto.options, Element::Field(id), &full_name, options_path);
        self.add_symbol(&full_name, &path, Symbol::Field(id));
        id
    }

    fn check_field_scope(
        &mut self,
        proto: &FieldDescriptorProto,
        parent: Option<MessageId>,
        is_extension: bool,
        path: &[i32],
    ) -> Option<OneofId> {
        if is_extension {
            if proto.extendee.is_none() {
                let message = "FieldDescriptorProto.extendee not set for extension field.";
                self.error(path, ErrorLocation::Extendee, message);
            }
            if proto.oneof_index.is_some() {
                let message = "FieldDescriptorProto.oneof_index should not be set for extensions.";
                self.error(path, ErrorLocation::Type, message);
            }
            return None;
        }
        if proto.extendee.is_some() {
            let message = "FieldDescriptorProto.extendee set for non-extension field.";
            self.error(path, ErrorLocation::Extendee, message);
        }
        let index = proto.oneof_index?;
        let parent = &self.pool()[parent?];
        let oneof = usize::try_from(index)
            .ok()
            .and_then(|i| parent.oneofs.get(i));
        if let Some(oneof) = oneof {
            return Some(*oneof);
        }
        let message = format!(
            "FieldDescriptorProto.oneof_index {index} is out of range for type \"{}\".",
            parent.name
        );
        self.error(path, ErrorLocation::Type, message);
        None
    }

    fn build_extension_range(
        &mut self,
        proto: &ExtensionRange,
        parent: MessageId,
        index: usize,
        path: Vec<i32>,
    ) {
        let (start, end) = (proto.start.unwrap_or(0), proto.end.unwrap_or(0));
        if start <= 0 {
            self.request_number_range_hint(parent, &path, (start, end));
            let message = "Extension numbers must be positive integers.";
            self.error(&path, ErrorLocation::Number, message);
        }
        if start >= end {
            let message = "Extension range end number must be greater than start number.";
            self.error(&path, ErrorLocation::Number, message);
        }
        let settings = Settings::new(None);
        let range = ExtensionRangeNode {
            start,
            end,
            settings,
        };
        self.pool_mut()[parent].extension_ranges.push(range);
        let scope = self.pool()[parent].full_name.clone();
        let options_path = [path.as_slice(), &[3]].concat();
        let element = Element::ExtensionRange(parent, index);
        self.allocate_options(&proto.options, element, &scope, options_path);
    }

    fn build_reserved_range(&mut self, proto: &ReservedRange, parent: MessageId, path: &[i32]) {
        let (start, end) = (proto.start.unwrap_or(0), proto.end.unwrap_or(0));
        if start <= 0 {
            self.request_number_range_hint(parent, path, (start, end));
            let message = "Reserved numbers must be positive integers.";
            self.error(path, ErrorLocation::Number, message);
        }
        if start >= end {
            let message = "Reserved range end number must be greater than start number.";
            self.error(path, ErrorLocation::Number, message);
        }
        self.pool_mut()[parent].reserved_ranges.push((start, end));
    }

    fn build_oneof(
        &mut self,
        proto: &OneofDescriptorProto,
        parent: MessageId,
        index: usize,
        path: Vec<i32>,
    ) -> OneofId {
        let name = proto.name.clone().unwrap_or_default();
        let full_name = join_scope(&self.pool()[parent].full_name, &name);
        self.check_name_length(&full_name, &path);
        self.validate_name(&name, &path);
        let oneof = Oneof {
            name,
            full_name: full_name.clone(),
            containing_type: parent,
            index,
            path: path.clone(),
            fields: Vec::new(),
            settings: Settings::new(None),
        };
        let id = oneof.add_to(self.pool_mut());
        let options_path = [path.as_slice(), &[2]].concat();
        self.allocate_options(&proto.options, Element::Oneof(id), &full_name, options_path);
        self.add_symbol(&full_name, &path, Symbol::Oneof(id));
        id
    }

    fn build_enum(
        &mut self,
        proto: &EnumDescriptorProto,
        parent: Option<MessageId>,
        path: Vec<i32>,
    ) -> EnumId {
        let name = proto.name.clone().unwrap_or_default();
        let full_name = join_scope(self.scope_name(parent), &name);
        self.check_name_length(&full_name, &path);
        self.validate_name(&name, &path);
        if proto.value.is_empty() {
            let message = "Enums must contain at least one value.";
            self.error(&path, ErrorLocation::Name, message);
        }
        let node = Enum {
            name,
            full_name: full_name.clone(),
            file: self.file,
            containing_type: parent,
            path: path.clone(),
            values: Vec::new(),
            reserved_ranges: Vec::new(),
            reserved_names: proto.reserved_name.clone(),
            visibility: proto.visibility.unwrap_or(Visibility::Unset),
            settings: Settings::new(None),
        };
        let id = node.add_to(self.pool_mut());
        for (i, value) in proto.value.iter().enumerate() {
            let child = self.build_enum_value(value, id, child_path(&path, 2, i));
            self.pool_mut()[id].values.push(child);
        }
        for (i, range) in proto.reserved_range.iter().enumerate() {
            let (start, end) = (range.start.unwrap_or(0), range.end.unwrap_or(0));
            if start > end {
                let message = "Reserved range end number must be greater than start number.";
                self.error(&child_path(&path, 4, i), ErrorLocation::Number, message);
            }
            self.pool_mut()[id].reserved_ranges.push((start, end));
        }
        for name in &proto.reserved_name {
            if name.len() > MAX_NAME_LENGTH {
                self.error(&path, ErrorLocation::Name, "Reserved name too long.");
            }
        }
        let options_path = [path.as_slice(), &[3]].concat();
        self.allocate_options(&proto.options, Element::Enum(id), &full_name, options_path);
        self.add_symbol(&full_name, &path, Symbol::Enum(id));
        self.check_enum_numbers(id, &path);
        id
    }

    /// Checks enum values and reservations against each other.
    fn check_enum_numbers(&mut self, id: EnumId, path: &[i32]) {
        let node = self.pool()[id].clone();
        let reserved = &node.reserved_ranges;
        for (i, (start1, end1)) in reserved.iter().enumerate() {
            for (start2, end2) in &reserved[i + 1..] {
                if end1 >= start2 && end2 >= start1 {
                    let message = format!(
                        "Reserved range {start2} to {end2} overlaps with already-defined range \
                         {start1} to {end1}."
                    );
                    self.error(&child_path(path, 4, i), ErrorLocation::Number, message);
                }
            }
        }
        let mut reserved_names = HashSet::new();
        for name in &node.reserved_names {
            if !reserved_names.insert(name) {
                let message = format!("Enum value \"{name}\" is reserved multiple times.");
                self.error_about(name, path, ErrorLocation::Name, message);
            }
        }
        for (i, value) in node.values.iter().enumerate() {
            let value = self.pool()[*value].clone();
            let (name, number) = (value.name, value.number);
            for (j, (start, end)) in reserved.iter().enumerate() {
                if *start <= number && number <= *end {
                    let message = format!("Enum value \"{name}\" uses reserved number {number}.");
                    let (subject, path) = (&value.full_name, child_path(path, 4, j));
                    self.error_about(subject, &path, ErrorLocation::Number, message);
                }
            }
            if reserved_names.contains(&name) {
                let message = format!("Enum value \"{name}\" is reserved.");
                self.error(&child_path(path, 2, i), ErrorLocation::Name, message);
            }
        }
    }

    fn build_enum_value(
        &mut self,
        proto: &EnumValueDescriptorProto,
        parent: EnumId,
        path: Vec<i32>,
    ) -> EnumValueId {
        let name = proto.name.clone().unwrap_or_default();
        let parent_message = self.pool()[parent].containing_type;
        let scope = self.scope_name(parent_message).to_string();
        let full_name = join_scope(&scope, &name);
        self.check_name_length(&full_name, &path);
        self.validate_name(&name, &path);
        let value = EnumValue {
            name: name.clone(),
            full_name: full_name.clone(),
            number: proto.number.unwrap_or(0),
            parent,
            path: path.clone(),
            settings: Settings::new(None),
        };
        let id = value.add_to(self.pool_mut());
        let options_path = [path.as_slice(), &[3]].concat();
        let element = Element::EnumValue(id);
        self.allocate_options(&proto.options, element, &full_name, options_path);
        let is_new_in_scope = self.add_symbol(&full_name, &path, Symbol::EnumValue(id));
        let is_new_in_enum = self.enum_value_names.insert((parent, name.clone()));
        if is_new_in_enum && !is_new_in_scope {
            let scope = if scope.is_empty() {
                "the global scope".to_string()
            } else {
                format!("\"{scope}\"")
            };
            let message = format!(
                "Note that enum values use C++ scoping rules, meaning that enum values are \
                 siblings of their type, not children of it.  Therefore, \"{name}\" must be \
                 unique within {scope}, not just within \"{}\".",
                self.pool()[parent].name
            );
            self.error(&path, ErrorLocation::Name, message);
        }
        id
    }

    fn build_service(&mut self, proto: &ServiceDescriptorProto, path: Vec<i32>) -> ServiceId {
        let name = proto.name.clone().unwrap_or_default();
        let full_name = join_scope(self.scope_name(None), &name);
        self.check_name_length(&full_name, &path);
        self.validate_name(&name, &path);
        let service = Service {
            name,
            full_name: full_name.clone(),
            file: self.file,
            path: path.clone(),
            methods: Vec::new(),
            settings: Settings::new(None),
        };
        let id = service.add_to(self.pool_mut());
        for (i, method) in proto.method.iter().enumerate() {
            let child = self.build_method(method, id, child_path(&path, 2, i));
            self.pool_mut()[id].methods.push(child);
        }
        let options_path = [path.as_slice(), &[3]].concat();
        self.allocate_options(
            &proto.options,
            Element::Service(id),
            &full_name,
            options_path,
        );
        self.add_symbol(&full_name, &path, Symbol::Service(id));
        id
    }

    fn build_method(
        &mut self,
        proto: &MethodDescriptorProto,
        service: ServiceId,
        path: Vec<i32>,
    ) -> MethodId {
        let name = proto.name.clone().unwrap_or_default();
        let full_name = join_scope(&self.pool()[service].full_name, &name);
        self.check_name_length(&full_name, &path);
        self.validate_name(&name, &path);
        let method = Method {
            name,
            full_name: full_name.clone(),
            service,
            path: path.clone(),
            input_type: None,
            output_type: None,
            client_streaming: proto.client_streaming == Some(true),
            server_streaming: proto.server_streaming == Some(true),
            settings: Settings::new(None),
        };
        let id = method.add_to(self.pool_mut());
        let options_path = [path.as_slice(), &[4]].concat();
        self.allocate_options(
            &proto.options,
            Element::Method(id),
            &full_name,
            options_path,
        );
        self.add_symbol(&full_name, &path, Symbol::Method(id));
        id
    }
}

pub(crate) fn implicit_default(field_type: FieldType) -> DefaultValue {
    match value_kind(field_type) {
        ValueKind::Int32 => DefaultValue::Int32(0),
        ValueKind::Int64 => DefaultValue::Int64(0),
        ValueKind::Uint32 => DefaultValue::Uint32(0),
        ValueKind::Uint64 => DefaultValue::Uint64(0),
        ValueKind::Float => DefaultValue::Float(0.0),
        ValueKind::Double => DefaultValue::Double(0.0),
        ValueKind::Bool => DefaultValue::Bool(false),
        ValueKind::String => DefaultValue::String(Vec::new()),
        ValueKind::Enum | ValueKind::Message => DefaultValue::Unset,
    }
}

/// Reads the text form of a default value. Enum values stay `Unset` until the
/// enum is known.
fn parse_default(field_type: FieldType, text: &str) -> Result<DefaultValue, String> {
    let invalid = || format!("Couldn't parse default value \"{text}\".");
    let signed = || {
        parse_c_integer(text)
            .map(|v| v.signed())
            .ok_or_else(invalid)
    };
    let unsigned = || {
        parse_c_integer(text)
            .map(|v| v.unsigned())
            .ok_or_else(invalid)
    };
    let float = || match text {
        "inf" => Ok(f64::INFINITY),
        "-inf" => Ok(f64::NEG_INFINITY),
        "nan" => Ok(f64::NAN),
        _ => text.parse::<f64>().map_err(|_| invalid()),
    };
    Ok(match value_kind(field_type) {
        ValueKind::Int32 => DefaultValue::Int32(signed()? as i32),
        ValueKind::Int64 => DefaultValue::Int64(signed()?),
        ValueKind::Uint32 => DefaultValue::Uint32(unsigned()? as u32),
        ValueKind::Uint64 => DefaultValue::Uint64(unsigned()?),
        ValueKind::Float => DefaultValue::Float(float()? as f32),
        ValueKind::Double => DefaultValue::Double(float()?),
        ValueKind::Bool => match text {
            "true" => DefaultValue::Bool(true),
            "false" => DefaultValue::Bool(false),
            _ => return Err("Boolean default must be true or false.".to_string()),
        },
        ValueKind::Enum => DefaultValue::Unset,
        ValueKind::String if field_type == FieldType::Bytes => {
            let bytes = c_unescape(text);
            DefaultValue::String(bytes.ok_or("Invalid escaping in default value.")?)
        }
        ValueKind::String => DefaultValue::String(text.as_bytes().to_vec()),
        ValueKind::Message => return Err("Messages can't have default values.".to_string()),
    })
}

/// An integer as read by the C function `strtol` with base 0.
struct CInteger {
    is_negative: bool,
    magnitude: u64,
}

impl CInteger {
    fn signed(&self) -> i64 {
        match (self.is_negative, i64::try_from(self.magnitude)) {
            (false, Ok(value)) => value,
            (true, Ok(value)) => -value,
            (false, Err(_)) => i64::MAX,
            (true, Err(_)) => i64::MIN,
        }
    }

    fn unsigned(&self) -> u64 {
        if self.is_negative {
            self.magnitude.wrapping_neg()
        } else {
            self.magnitude
        }
    }
}

/// `None` when the text is not entirely an integer.
fn parse_c_integer(text: &str) -> Option<CInteger> {
    let text = text.trim_start();
    let (is_negative, digits) = match text.as_bytes().first()? {
        b'-' => (true, &text[1..]),
        b'+' => (false, &text[1..]),
        _ => (false, text),
    };
    let lower = digits.to_ascii_lowercase();
    let (radix, digits) = match lower.strip_prefix("0x") {
        Some(rest) => (16, rest),
        None if lower.starts_with('0') => (8, lower.as_str()),
        None => (10, lower.as_str()),
    };
    if digits.is_empty() || !digits.chars().all(|c| c.is_digit(radix)) {
        return None;
    }
    Some(CInteger {
        is_negative,
        magnitude: u64::from_str_radix(digits, radix).unwrap_or(u64::MAX),
    })
}
