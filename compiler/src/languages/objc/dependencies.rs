//! Finds the imported files whose extensions a file has to register.

use crate::analyzer::pool::{DescriptorPool, FieldId, FileId, MessageId};
use crate::languages::objc::extension::is_custom_option;
use std::collections::{HashMap, HashSet};
use std::rc::Rc;

/// The imports of a file, direct or not, that matter for extensions.
#[derive(Default)]
struct Dependencies {
    has_extensions: bool,
    /// Files that cover all imports with extensions.
    minimal: HashSet<FileId>,
    /// Files that the ones in `minimal` cover.
    covered: HashSet<FileId>,
}

/// Remembers the results for the files that several files import.
pub struct ExtensionDependencies<'a> {
    pool: &'a DescriptorPool,
    includes_custom_options: bool,
    known: HashMap<FileId, Rc<Dependencies>>,
}

impl<'a> ExtensionDependencies<'a> {
    pub fn new(pool: &'a DescriptorPool, includes_custom_options: bool) -> Self {
        Self {
            pool,
            includes_custom_options,
            known: HashMap::new(),
        }
    }

    /// The fewest files that cover all imports with extensions, by name.
    pub fn minimal_files(&mut self, file: FileId) -> Vec<FileId> {
        let dependencies = self.dependencies(file);
        let mut files: Vec<FileId> = dependencies.minimal.iter().copied().collect();
        files.sort_by_key(|id| &self.pool[*id].name);
        files
    }

    fn dependencies(&mut self, file: FileId) -> Rc<Dependencies> {
        if let Some(known) = self.known.get(&file) {
            return known.clone();
        }
        let mut result = Dependencies {
            has_extensions: self.has_extensions(file),
            ..Default::default()
        };
        let pool = self.pool;
        for imported in &pool[file].dependencies {
            let dependencies = self.dependencies(*imported);
            result.covered.extend(&dependencies.covered);
            if dependencies.has_extensions {
                result.minimal.insert(*imported);
                result.covered.extend(&dependencies.minimal);
            } else {
                result.minimal.extend(&dependencies.minimal);
            }
        }
        let covered = &result.covered;
        result.minimal.retain(|file| !covered.contains(file));
        let result = Rc::new(result);
        self.known.insert(file, result.clone());
        result
    }

    fn has_extensions(&self, file: FileId) -> bool {
        let file = &self.pool[file];
        self.counts_any(&file.extensions)
            || file.messages.iter().any(|id| self.declares_extensions(*id))
    }

    fn declares_extensions(&self, message: MessageId) -> bool {
        let message = &self.pool[message];
        self.counts_any(&message.extensions)
            || message
                .nested
                .iter()
                .any(|id| self.declares_extensions(*id))
    }

    fn counts_any(&self, extensions: &[FieldId]) -> bool {
        let mut extensions = extensions.iter();
        extensions.any(|id| self.includes_custom_options || !is_custom_option(self.pool, *id))
    }
}
