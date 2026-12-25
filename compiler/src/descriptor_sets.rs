//! Files read from `--descriptor_set_in`.

use protoc_rs_analyzer::problem::{FileDatabase, Problem};
use protoc_rs_schema::*;
use std::collections::HashMap;

use crate::error_printer::ErrorPrinter;
use crate::symbol_index::SymbolIndex;
use crate::{error_text, Failed};

/// Files from one or more descriptor sets.
pub(crate) struct DescriptorSets<'p> {
    /// Files of each set, without those of earlier sets.
    sets: Vec<Vec<FileDescriptorProto>>,
    /// Index of each set.
    indexes: Vec<SymbolIndex>,
    printer: Option<&'p ErrorPrinter<'p>>,
}

/// A file whose parts may come from different sets.
struct MergedFile {
    file: FileDescriptorProto,
    /// Number of the set that has the declarations.
    set: Option<usize>,
    declarations_from: Option<String>,
    source_info_from: Option<String>,
}

fn read_set(name: &str) -> Result<FileDescriptorSet, Failed> {
    let bytes = std::fs::read(name).map_err(|error| {
        eprintln!("{name}: {}", error_text(&error));
        Failed
    })?;
    FileDescriptorSet::from_bytes(&bytes).map_err(|_| {
        eprintln!("{name}: Unable to parse.");
        Failed
    })
}

fn has_declarations(file: &FileDescriptorProto) -> bool {
    let only_name = FileDescriptorProto {
        name: file.name.clone(),
        ..Default::default()
    };
    file.source_code_info.is_none() || without_source_info(file) != only_name
}

fn without_source_info(file: &FileDescriptorProto) -> FileDescriptorProto {
    FileDescriptorProto {
        source_code_info: None,
        ..file.clone()
    }
}

impl MergedFile {
    fn add(&mut self, file: FileDescriptorProto, set: usize, set_name: &str) {
        let has_declarations = has_declarations(&file);
        let conflicts = [
            (
                &self.declarations_from,
                has_declarations && without_source_info(&self.file) != without_source_info(&file),
                "core descriptor schema",
            ),
            (
                &self.source_info_from,
                file.source_code_info.is_some()
                    && self.file.source_code_info != file.source_code_info,
                "source_code_info",
            ),
        ];
        for (from, is_different, part) in conflicts {
            if let Some(from) = from.as_ref().filter(|_| is_different) {
                eprintln!(
                    "{set_name}: FileDescriptorProto for \"{}\" in --descriptor_set_in has \
                     conflicting {part} with \"{from}\".",
                    file.name.as_deref().unwrap_or_default()
                );
            }
        }
        let source_info = file.source_code_info.clone();
        if has_declarations && self.declarations_from.is_none() {
            self.set = Some(set);
            self.declarations_from = Some(set_name.to_string());
            self.file = FileDescriptorProto {
                source_code_info: self.file.source_code_info.take(),
                ..file
            };
        }
        if source_info.is_some() && self.source_info_from.is_none() {
            self.source_info_from = Some(set_name.to_string());
            self.file.source_code_info = source_info;
        }
    }
}

impl<'p> DescriptorSets<'p> {
    pub(crate) fn read(names: &[String]) -> Result<Self, Failed> {
        let mut files: Vec<MergedFile> = Vec::new();
        let mut index: HashMap<String, usize> = HashMap::new();
        for (set, set_name) in names.iter().enumerate() {
            for file in read_set(set_name)?.file {
                let name = file.name.clone().unwrap_or_default();
                let position = *index.entry(name.clone()).or_insert_with(|| {
                    files.push(MergedFile {
                        file: FileDescriptorProto {
                            name: Some(name),
                            ..Default::default()
                        },
                        set: None,
                        declarations_from: None,
                        source_info_from: None,
                    });
                    files.len() - 1
                });
                files[position].add(file, set, set_name);
            }
        }
        let mut sets = vec![Vec::new(); names.len()];
        for merged in files {
            let Some(set) = merged.set else {
                eprintln!(
                    "No instance of FileDescriptorProto for \"{}\" in --descriptor_set_in \
                     contains core descriptor schema.",
                    merged.file.name.unwrap_or_default()
                );
                return Err(Failed);
            };
            sets[set].push(merged.file);
        }
        let indexes = sets.iter().map(|files| SymbolIndex::new(files));
        let indexes = indexes.collect::<Result<_, String>>().map_err(|message| {
            eprintln!("{message}");
            Failed
        })?;
        Ok(Self {
            sets,
            indexes,
            printer: None,
        })
    }

    /// Where to print messages about the files.
    pub(crate) fn set_printer(&mut self, printer: &'p ErrorPrinter<'p>) {
        self.printer = Some(printer);
    }

    pub(crate) fn find(&self, name: &str) -> Option<&FileDescriptorProto> {
        let mut files = self.sets.iter().flatten();
        files.find(|file| file.name.as_deref() == Some(name))
    }
}

impl FileDatabase for DescriptorSets<'_> {
    fn find_file(&mut self, name: &str, _report_missing: bool) -> Option<FileDescriptorProto> {
        self.find(name).cloned()
    }

    fn find_file_containing_symbol(&mut self, full_name: &str) -> Option<FileDescriptorProto> {
        let mut sets = self.sets.iter().zip(&self.indexes);
        sets.find_map(|(files, index)| Some(files[index.find(full_name)?].clone()))
    }

    fn report(&mut self, problem: Problem) {
        if let Some(printer) = self.printer {
            printer.print_about_file(&problem.file, problem.severity, &problem.message);
        }
    }
}
