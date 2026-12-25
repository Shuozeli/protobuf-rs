//! `compiler::Importer` and `compiler::DiskSourceTree`.

use protoc_rs_analyzer::pool::DescriptorPool;
use protoc_rs_analyzer::{
    Diagnostic, DiagnosticSink, FileResolver, PoolBuilder, Severity, SourceDatabase,
};
use protoc_rs_compiler::source_tree::{SourceTree, VirtualFile};
use std::ffi::c_void;

use crate::calls::{count, Area};
use crate::ffi::{slice, with_sink, Bytes, Sink, SourceMessage, SourceReporter};
use crate::pool::PoolSettings;

/// A `SourceTree` of the caller.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CallerTree {
    context: *mut c_void,
    /// Fills the sink with the file, or with the reason why there is none.
    read: unsafe extern "C" fn(*mut c_void, Bytes, Sink) -> bool,
}

impl FileResolver for CallerTree {
    fn resolve(&self, name: &str) -> Option<String> {
        let source = self.read(name).ok()?;
        Some(String::from_utf8_lossy(&source).into_owned())
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        // SAFETY: the tree is valid while `protoc_rs_importer_import` runs.
        let read = |sink| unsafe { (self.read)(self.context, name.into(), sink) };
        match with_sink(read) {
            (true, source) => Ok(source),
            (false, error) => Err(String::from_utf8_lossy(&error).into_owned()),
        }
    }
}

impl DiagnosticSink for SourceReporter {
    fn report(&self, diagnostic: Diagnostic) {
        let message = SourceMessage {
            file: diagnostic.file.as_str().into(),
            text: diagnostic.message.as_str().into(),
            line: diagnostic.line,
            column: diagnostic.column,
            is_warning: diagnostic.severity == Severity::Warning,
        };
        // SAFETY: the reporter is valid while `protoc_rs_importer_import` runs.
        unsafe { SourceReporter::report(*self, &message) };
    }
}

#[no_mangle]
pub extern "C" fn protoc_rs_importer_new() -> *mut DescriptorPool {
    Box::into_raw(Box::default())
}

/// # Safety
///
/// See the crate. `importer` is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_importer_free(importer: *mut DescriptorPool) {
    // SAFETY: it is from `protoc_rs_importer_new`.
    drop(unsafe { Box::from_raw(importer) });
}

/// Compiles a file and keeps it for the next call.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_importer_import(
    importer: &mut DescriptorPool,
    name: Bytes,
    tree: CallerTree,
    settings: PoolSettings,
    reporter: SourceReporter,
) -> bool {
    count(Area::Importer);
    let mut database = SourceDatabase::new(&tree, &reporter, None);
    let pool = std::mem::take(importer);
    let mut builder = PoolBuilder::with_pool(pool, &mut database, settings.config());
    // SAFETY: the names are valid during the call.
    let is_ok = unsafe {
        settings.apply(&mut builder);
        builder.find_file(&name.text()).is_some()
    };
    *importer = builder.into_pool();
    is_ok
}

/// A directory of a `DiskSourceTree`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Mapping {
    virtual_path: Bytes,
    disk_path: Bytes,
}

/// # Safety
///
/// `mappings` must be valid for `count` elements.
unsafe fn disk_tree(mappings: *const Mapping, count: usize) -> SourceTree {
    let mut tree = SourceTree::default();
    // SAFETY: as promised by the caller.
    unsafe {
        for mapping in slice(mappings, count) {
            tree.map_path(&mapping.virtual_path.text(), &mapping.disk_path.text());
        }
    }
    tree
}

/// Finds a file on disk. `result` gets its path, or the reason why it cannot
/// be opened.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_disk_file(
    mappings: *const Mapping,
    mapping_count: usize,
    name: Bytes,
    result: Sink,
) -> bool {
    count(Area::SourceTree);
    // SAFETY: all arguments are valid during the call.
    unsafe {
        let tree = disk_tree(mappings, mapping_count);
        let found = tree.disk_file(&name.text());
        match &found {
            Ok(text) | Err(text) => result.set(text.as_bytes()),
        }
        found.is_ok()
    }
}

/// Finds the name in the tree of a file on disk. Returns a number of
/// `DiskSourceTree::DiskFileToVirtualFileResult`.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_virtual_file(
    mappings: *const Mapping,
    mapping_count: usize,
    disk_file: Bytes,
    name: Sink,
    shadowing_file: Sink,
) -> i32 {
    count(Area::SourceTree);
    // SAFETY: all arguments are valid during the call.
    unsafe {
        let tree = disk_tree(mappings, mapping_count);
        match tree.virtual_file(&disk_file.text()) {
            VirtualFile::Found(found) => {
                name.set(found.as_bytes());
                0
            }
            VirtualFile::Shadowed { name: found, other } => {
                name.set(found.as_bytes());
                shadowing_file.set(other.as_bytes());
                1
            }
            VirtualFile::CannotOpen { name: found, .. } => {
                name.set(found.as_bytes());
                2
            }
            VirtualFile::NoMapping => 3,
        }
    }
}
