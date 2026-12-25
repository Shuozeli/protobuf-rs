//! `StripSourceRetentionOptions` and `FeatureResolver`.

use protoc_rs::analyzer::features::{self, FeatureResolver};
use protoc_rs::analyzer::pool::{DescriptorPool, Symbol};
use protoc_rs::analyzer::{strip_source_retention_options, Severity};
use protoc_rs::schema::{
    DescriptorMessage, Edition, FeatureSet, FeatureSetDefaults, FeatureSupport, FileDescriptorProto,
};

use crate::calls::{count, Area};
use crate::ffi::{slice, Bytes, Sink, SourceMessage, SourceReporter};
use crate::pool::link_files;

/// Removes the options that are only for source files. `pool_files` has the
/// files that declare options.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_strip_options(pool_files: Bytes, file: Bytes, result: Sink) {
    count(Area::Retention);
    // SAFETY: all arguments are valid during the call.
    unsafe {
        let pool = link_files(pool_files.get());
        let mut file = FileDescriptorProto::from_bytes(file.get()).unwrap_or_default();
        strip_source_retention_options(&pool, &mut file);
        result.set(&file.to_bytes());
    }
}

/// # Safety
///
/// The sink must be valid.
unsafe fn finish<M: DescriptorMessage>(outcome: Result<M, String>, result: Sink) -> bool {
    // SAFETY: as promised by the caller.
    unsafe {
        match &outcome {
            Ok(message) => result.set(&message.to_bytes()),
            Err(error) => result.set(error.as_bytes()),
        }
    }
    outcome.is_ok()
}

/// `result` gets a `FeatureSetDefaults` or an error text. An empty name stands
/// for an extension that is not known.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_compile_feature_defaults(
    pool_files: Bytes,
    extensions: *const Bytes,
    extension_count: usize,
    minimum_edition: i32,
    maximum_edition: i32,
    result: Sink,
) -> bool {
    count(Area::Features);
    // SAFETY: all arguments are valid during the call.
    unsafe {
        let pool = link_files(pool_files.get());
        let names = slice(extensions, extension_count).iter();
        let extensions: Result<Vec<_>, String> = names
            .map(|name| match pool.find_symbol(&name.text()) {
                Some(Symbol::Field(field)) => Ok(field),
                _ => Err("Unknown extension of google.protobuf.FeatureSet.".to_string()),
            })
            .collect();
        let defaults = extensions.and_then(|extensions| {
            let (minimum, maximum) = (Edition(minimum_edition), Edition(maximum_edition));
            features::compile_defaults(&pool, &extensions, minimum, maximum)
        });
        finish(defaults, result)
    }
}

/// Checks defaults and reads the features of an edition from them.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_resolver_features(
    defaults: Bytes,
    edition: i32,
    result: Sink,
) -> bool {
    count(Area::Features);
    // SAFETY: all arguments are valid during the call.
    unsafe {
        let defaults = FeatureSetDefaults::from_bytes(defaults.get()).unwrap_or_default();
        let resolver = FeatureResolver::new(Edition(edition), &defaults, false);
        finish(
            resolver.map(|resolver| resolver.defaults.as_ref().clone()),
            result,
        )
    }
}

/// Reads the features of an edition from defaults.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_edition_features(
    defaults: Bytes,
    edition: i32,
    result: Sink,
) -> bool {
    count(Area::Features);
    // SAFETY: all arguments are valid during the call.
    unsafe {
        let defaults = FeatureSetDefaults::from_bytes(defaults.get()).unwrap_or_default();
        finish(
            features::features_of_edition(Edition(edition), &defaults),
            result,
        )
    }
}

/// Merges the features of an element into those of its parent.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_merge_features(
    parent: Bytes,
    child: Bytes,
    result: Sink,
) -> bool {
    count(Area::Features);
    // SAFETY: all arguments are valid during the call.
    unsafe {
        let parent = FeatureSet::from_bytes(parent.get()).unwrap_or_default();
        let child = FeatureSet::from_bytes(child.get()).unwrap_or_default();
        finish(features::merge_features(&parent, &child), result)
    }
}

/// Checks that an options or features message only has what exists in an
/// edition.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_check_lifetimes(
    pool_files: Bytes,
    type_name: Bytes,
    message: Bytes,
    edition: i32,
    reporter: SourceReporter,
) {
    count(Area::Features);
    // SAFETY: all arguments are valid during the call.
    unsafe {
        let pool = link_files(pool_files.get());
        let type_name = type_name.text();
        let problems =
            features::options_lifetimes(&pool, Edition(edition), &type_name, message.get());
        for (severity, text) in problems {
            reporter.report(&SourceMessage {
                file: "".into(),
                text: text.as_str().into(),
                line: -1,
                column: 0,
                is_warning: severity == Severity::Warning,
            });
        }
    }
}

/// `error` gets a text if the option `feature_support` is not consistent.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_check_feature_support(
    support: Bytes,
    name: Bytes,
    error: Sink,
) -> bool {
    count(Area::Features);
    // SAFETY: all arguments are valid during the call.
    unsafe {
        let support = FeatureSupport::from_bytes(support.get()).unwrap_or_default();
        let outcome = features::validate_support(&support, &name.text());
        if let Err(text) = &outcome {
            error.set(text.as_bytes());
        }
        outcome.is_ok()
    }
}

/// As `protoc_rs_check_feature_support`, for a field and the values of its
/// enum.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_check_field_support(
    pool_files: Bytes,
    name: Bytes,
    error: Sink,
) -> bool {
    count(Area::Features);
    // SAFETY: all arguments are valid during the call.
    unsafe {
        let pool: DescriptorPool = link_files(pool_files.get());
        let name = name.text();
        let outcome = match pool.find_symbol(&name) {
            Some(Symbol::Field(field)) => features::validate_field_support(&pool, field),
            _ => Err(format!("There is no field {name}.")),
        };
        if let Err(text) = &outcome {
            error.set(text.as_bytes());
        }
        outcome.is_ok()
    }
}
