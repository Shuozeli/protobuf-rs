//! Maps the names used in `import` to files on disk.

use protoc_rs_analyzer::{FileResolver, WellKnownResolver};
use std::fs::File;
use std::io::{ErrorKind, Read};
use std::path::Path;

use crate::{error_text, Failed};

const INVALID_VIRTUAL_PATH: &str = "Backslashes, consecutive slashes, \".\", or \"..\" are not \
                                    allowed in the virtual path";

struct Mapping {
    virtual_path: String,
    disk_path: String,
}

/// The directories given with `--proto_path`.
#[derive(Default)]
pub struct SourceTree {
    mappings: Vec<Mapping>,
    /// Whether files that come with `protoc` are found even if they are in
    /// none of the directories.
    has_common_files: bool,
}

/// Name in the tree of a file on disk.
pub enum VirtualFile {
    Found(String),
    /// Another file on disk has the same name and comes first.
    Shadowed {
        name: String,
        other: String,
    },
    CannotOpen {
        name: String,
        error: String,
    },
    /// No directory of the tree has the file.
    NoMapping,
}

pub(crate) fn is_absolute_windows_path_start(path: &str) -> bool {
    let bytes = path.as_bytes();
    cfg!(windows)
        && bytes.len() >= 3
        && bytes[0].is_ascii_alphabetic()
        && bytes[1] == b':'
        && matches!(bytes[2], b'/' | b'\\')
}

pub(crate) fn is_absolute_windows_path(path: &str) -> bool {
    is_absolute_windows_path_start(path) && path.rfind(':') == Some(1)
}

fn canonicalize(path: &str) -> String {
    let path = if cfg!(windows) {
        path.replace('\\', "/")
    } else {
        path.to_string()
    };
    let parts = path
        .split('/')
        .filter(|part| !part.is_empty() && *part != ".");
    let mut canonical = parts.collect::<Vec<_>>().join("/");
    if path.starts_with('/') {
        canonical.insert(0, '/');
    }
    if path.ends_with('/') && !matches!(canonical.as_str(), "" | "/") {
        canonical.push('/');
    }
    canonical
}

fn has_parent_reference(path: &str) -> bool {
    path.split('/').any(|part| part == "..")
}

fn apply_mapping(name: &str, old_prefix: &str, new_prefix: &str) -> Option<String> {
    let rest = if old_prefix.is_empty() {
        if name.starts_with('/') || is_absolute_windows_path(name) {
            return None;
        }
        name
    } else {
        let rest = name.strip_prefix(old_prefix)?;
        if rest.is_empty() {
            return Some(new_prefix.to_string());
        }
        match rest.strip_prefix('/') {
            Some(rest) => rest,
            None if old_prefix.ends_with('/') => rest,
            None => return None,
        }
    };
    if has_parent_reference(rest) {
        return None;
    }
    Some(match new_prefix {
        "" => rest.to_string(),
        prefix => format!("{prefix}/{rest}"),
    })
}

fn open(path: &str) -> std::io::Result<File> {
    let file = File::open(path)?;
    if file.metadata()?.is_dir() {
        return Err(std::io::Error::other("Input file is a directory."));
    }
    Ok(file)
}

impl SourceTree {
    pub fn map_path(&mut self, virtual_path: &str, disk_path: &str) {
        self.mappings.push(Mapping {
            virtual_path: virtual_path.to_string(),
            disk_path: canonicalize(disk_path),
        });
    }

    pub(crate) fn add_common_files(&mut self) {
        self.has_common_files = true;
    }

    fn common_file(&self, name: &str) -> Option<String> {
        if !self.has_common_files {
            return None;
        }
        WellKnownResolver.resolve(name)
    }

    fn open_virtual(&self, name: &str) -> Result<(String, File), String> {
        if name != canonicalize(name) || has_parent_reference(name) {
            return Err(INVALID_VIRTUAL_PATH.to_string());
        }
        for mapping in &self.mappings {
            let path = apply_mapping(name, &mapping.virtual_path, &mapping.disk_path);
            let Some(path) = path else {
                continue;
            };
            match open(&path) {
                Ok(file) => return Ok((path, file)),
                Err(error) if error.kind() == ErrorKind::PermissionDenied => {
                    return Err(format!("Read access is denied for file: {path}"));
                }
                Err(_) => {}
            }
        }
        Err("File not found.".to_string())
    }

    /// Where a file is on disk, or the reason why it cannot be opened.
    pub fn disk_file(&self, name: &str) -> Result<String, String> {
        self.open_virtual(name).map(|(path, _)| path)
    }

    fn has_file(&self, name: &str) -> bool {
        self.disk_file(name).is_ok() || self.common_file(name).is_some()
    }

    pub fn virtual_file(&self, disk_file: &str) -> VirtualFile {
        let canonical = canonicalize(disk_file);
        let mapped = self.mappings.iter().enumerate().find_map(|(i, mapping)| {
            let name = apply_mapping(&canonical, &mapping.disk_path, &mapping.virtual_path)?;
            Some((i, name))
        });
        let Some((index, name)) = mapped else {
            return VirtualFile::NoMapping;
        };
        for mapping in &self.mappings[..index] {
            let other = apply_mapping(&name, &mapping.virtual_path, &mapping.disk_path);
            if let Some(other) = other.filter(|path| Path::new(path).exists()) {
                return VirtualFile::Shadowed { name, other };
            }
        }
        match open(disk_file) {
            Ok(_) => VirtualFile::Found(name),
            Err(error) => VirtualFile::CannotOpen {
                name,
                error: error_text(&error),
            },
        }
    }

    /// Turns a file argument into the name the file has in the tree.
    /// `is_known` tells whether a name exists outside of the tree.
    pub(crate) fn make_relative(
        &self,
        file: &str,
        is_known: impl Fn(&str) -> bool,
    ) -> Result<String, Failed> {
        let is_name = || self.has_file(file) || is_known(file);
        if !Path::new(file).exists() {
            if is_name() {
                return Ok(file.to_string());
            }
            eprintln!("Could not make proto path relative: {file}: No such file or directory");
            return Err(Failed);
        }
        match self.virtual_file(file) {
            VirtualFile::Found(name) => Ok(name),
            VirtualFile::Shadowed { other, .. } => {
                eprintln!(
                    "{file}: Input is shadowed in the --proto_path by \"{other}\".  Either use \
                     the latter file as your input or reorder the --proto_path so that the \
                     former file's location comes first."
                );
                Err(Failed)
            }
            VirtualFile::CannotOpen { .. } if is_known(file) => Ok(file.to_string()),
            VirtualFile::CannotOpen { error: message, .. } => {
                eprintln!("Could not map to virtual file: {file}: {message}");
                Err(Failed)
            }
            VirtualFile::NoMapping if is_name() => Ok(file.to_string()),
            VirtualFile::NoMapping => {
                eprintln!(
                    "{file}: File does not reside within any path specified using --proto_path \
                     (or -I).  You must specify a --proto_path which encompasses this file.  \
                     Note that the proto_path must be an exact prefix of the .proto file names \
                     -- protoc is too dumb to figure out when two paths (e.g. absolute and \
                     relative) are equivalent (it's harder than you think)."
                );
                Err(Failed)
            }
        }
    }
}

impl FileResolver for SourceTree {
    fn resolve(&self, name: &str) -> Option<String> {
        let source = self.read(name).ok()?;
        Some(String::from_utf8_lossy(&source).into_owned())
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        let (path, mut file) = match (self.open_virtual(name), self.common_file(name)) {
            (Ok(found), _) => found,
            (Err(_), Some(text)) => return Ok(text.into_bytes()),
            (Err(error), None) => return Err(error),
        };
        let mut source = Vec::new();
        match file.read_to_end(&mut source) {
            Ok(_) => Ok(source),
            Err(error) => Err(format!("{path}: {}", error_text(&error))),
        }
    }
}

/// The directory with the `.proto` files installed next to this program.
pub(crate) fn installed_proto_path() -> Option<String> {
    let program = std::env::current_exe().ok()?;
    let directory = program.parent()?;
    let candidates = [
        Some(directory.to_path_buf()),
        Some(directory.join("include")),
        directory.parent().map(|parent| parent.join("include")),
    ];
    let mut candidates = candidates.into_iter().flatten();
    let path = candidates.find(|path| path.join("google/protobuf/descriptor.proto").exists())?;
    Some(path.to_string_lossy().into_owned())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn mapping_replaces_whole_path_components_only() {
        // Arrange
        let cases = [
            ("foo/bar", "", "", Some("foo/bar")),
            ("foo", "", "bar", Some("bar/foo")),
            ("foo", "foo", "bar", Some("bar")),
            ("foo/baz", "foo", "bar", Some("bar/baz")),
            ("foobar", "foo", "baz", None),
            ("foo/../baz", "foo", "bar", None),
            ("/foo", "", "bar", None),
            ("/foo", "/", "bar", Some("bar/foo")),
            ("../foo", "", "bar", None),
        ];

        for (name, old_prefix, new_prefix, expected) in cases {
            // Act
            let mapped = apply_mapping(name, old_prefix, new_prefix);

            // Assert
            assert_eq!(
                mapped.as_deref(),
                expected,
                "{name} {old_prefix} {new_prefix}"
            );
        }
    }

    #[test]
    fn canonical_paths_have_no_empty_or_dot_components() {
        // Arrange
        let cases = [
            ("./foo//bar/.", "foo/bar"),
            ("/a/./b/", "/a/b/"),
            ("/", "/"),
            (".", ""),
            ("./", ""),
            ("..", ".."),
        ];

        for (path, expected) in cases {
            // Act
            let canonical = canonicalize(path);

            // Assert
            assert_eq!(canonical, expected);
        }
    }
}
