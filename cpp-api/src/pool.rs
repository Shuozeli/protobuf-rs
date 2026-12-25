//! `DescriptorPool::BuildFile`.

use protoc_rs::analyzer::pool::DescriptorPool;
use protoc_rs::analyzer::problem::{FileDatabase, Place, Problem};
use protoc_rs::analyzer::{BuildConfig, ExtensionDeclarations, PoolBuilder, Severity};
use protoc_rs::parser::ErrorLocation;
use protoc_rs::schema::{
    DescriptorMessage, FeatureSetDefaults, FileDescriptorProto, FileDescriptorSet,
};

use crate::calls::{count, Area};
use crate::element_names::element_name;
use crate::ffi::{location_number, slice, Bytes, DirectInput, ElementMessage, ElementReporter};

/// What was set for a `DescriptorPool`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct PoolSettings {
    /// A `FeatureSetDefaults`.
    feature_defaults: Bytes,
    direct_inputs: *const DirectInput,
    direct_input_count: usize,
    /// An `ExtDeclEnforcementLevel`.
    extension_declarations: u8,
    enforce_naming_style: bool,
    enforce_limits: bool,
    enforce_visibility: bool,
    check_feature_support: bool,
}

impl PoolSettings {
    pub fn config(self) -> BuildConfig {
        let mut config = BuildConfig::new(match self.extension_declarations {
            0 => ExtensionDeclarations::Ignore,
            1 => ExtensionDeclarations::CheckCustom,
            _ => ExtensionDeclarations::CheckAll,
        });
        config.enforce_naming_style = self.enforce_naming_style;
        config.enforce_limits = self.enforce_limits;
        config.enforce_visibility = self.enforce_visibility;
        config.check_feature_support = self.check_feature_support;
        config
    }

    /// # Safety
    ///
    /// The members must be valid.
    pub unsafe fn apply(self, builder: &mut PoolBuilder) {
        // SAFETY: as promised by the caller.
        unsafe {
            if let Ok(defaults) = FeatureSetDefaults::from_bytes(self.feature_defaults.get()) {
                builder.set_feature_defaults(defaults);
            }
            for input in slice(self.direct_inputs, self.direct_input_count) {
                builder.add_direct_input_file(&input.name.text(), input.severity());
            }
        }
    }
}

/// Has no files, so that missing imports are errors, and collects messages.
#[derive(Default)]
struct Problems(Vec<Problem>);

impl FileDatabase for Problems {
    fn find_file(&mut self, _name: &str, _report_missing: bool) -> Option<FileDescriptorProto> {
        None
    }

    fn has_files(&self) -> bool {
        false
    }

    fn report(&mut self, problem: Problem) {
        self.0.push(problem);
    }
}

/// Links files that were checked before. Every file comes after its imports.
pub fn link_files(files: &[u8]) -> DescriptorPool {
    let files = FileDescriptorSet::from_bytes(files).unwrap_or_default();
    let mut ignored = Problems::default();
    let mut config = BuildConfig::for_generators();
    config.check_lifetimes = false;
    let mut builder = PoolBuilder::new(&mut ignored, config);
    for file in &files.file {
        builder.add_file(file);
    }
    builder.into_pool()
}

/// # Safety
///
/// The reporter must be valid.
unsafe fn report(file: &FileDescriptorProto, problem: &Problem, reporter: ElementReporter) {
    let (path, location) = match &problem.place {
        Place::Element(path, location) => (path.as_slice(), *location),
        Place::Import(_) => (&[][..], ErrorLocation::Import),
    };
    let element = match (&problem.subject, &problem.place) {
        (Some(subject), _) => subject.clone(),
        (None, Place::Element(..)) => element_name(file, path, location),
        (None, Place::Import(name)) => name.clone(),
    };
    let message = ElementMessage {
        file: problem.file.as_str().into(),
        element: element.as_str().into(),
        path: path.as_ptr(),
        path_size: path.len(),
        location: location_number(location),
        is_warning: problem.severity == Severity::Warning,
        text: problem.message.as_str().into(),
    };
    // SAFETY: as promised by the caller.
    unsafe { reporter.report(&message) };
}

/// Checks whether a file can be added to the files that are in a pool.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_pool_check_file(
    pool_files: Bytes,
    file: Bytes,
    settings: PoolSettings,
    reporter: ElementReporter,
) -> bool {
    count(Area::DescriptorPool);
    // SAFETY: all arguments are valid during the call.
    let (pool_files, file) = unsafe { (pool_files.get(), file.get()) };
    let file = FileDescriptorProto::from_bytes(file).unwrap_or_default();
    let mut problems = Problems::default();
    let mut builder =
        PoolBuilder::with_pool(link_files(pool_files), &mut problems, settings.config());
    // SAFETY: the settings are valid during the call.
    unsafe { settings.apply(&mut builder) };
    let is_ok = builder.add_file(&file).is_some();
    for problem in &problems.0 {
        // SAFETY: the reporter is valid.
        unsafe { report(&file, problem, reporter) };
    }
    is_ok
}
