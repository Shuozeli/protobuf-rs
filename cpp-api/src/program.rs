//! `compiler::CommandLineInterface` and the code generators.

use protoc_rs_compiler::{CustomGenerator, FeatureExtensions, Program};
use protoc_rs_schema::plugin::{CodeGeneratorRequest, CodeGeneratorResponse};
use protoc_rs_schema::{DescriptorMessage, Edition, FileDescriptorSet};
use std::ffi::c_void;
use std::io::Write;

use crate::calls::{count, Area};
use crate::ffi::{slice, with_sink, Bytes, Sink};

/// A `CodeGenerator` of the caller.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct CallerGenerator {
    flag: Bytes,
    /// Empty if there is none.
    option_flag: Bytes,
    help: Bytes,
    supported_features: u64,
    minimum_edition: i32,
    maximum_edition: i32,
    /// A `FileDescriptorSet` with the files of the feature extensions.
    feature_files: Bytes,
    /// Full names. Empty for an extension that is not known.
    feature_names: *const Bytes,
    feature_count: usize,
    context: *mut c_void,
    /// Turns a `CodeGeneratorRequest` into a `CodeGeneratorResponse`, or fills
    /// the sink with an error text.
    generate: unsafe extern "C" fn(*mut c_void, Bytes, Sink) -> bool,
}

fn failure(text: Vec<u8>) -> String {
    String::from_utf8_lossy(&text).into_owned()
}

impl CallerGenerator {
    fn run(self, request: &CodeGeneratorRequest) -> Result<CodeGeneratorResponse, String> {
        let request = request.to_bytes();
        // SAFETY: the generator is valid while the program can run.
        let generate =
            |sink| unsafe { (self.generate)(self.context, request.as_slice().into(), sink) };
        let response = match with_sink(generate) {
            (true, response) => response,
            (false, error) => return Err(failure(error)),
        };
        let response = CodeGeneratorResponse::from_bytes(&response)
            .map_err(|error| format!("Invalid response: {error:?}"))?;
        match response.error {
            Some(error) if !error.is_empty() => Err(error),
            _ => Ok(response),
        }
    }
}

#[no_mangle]
pub extern "C" fn protoc_rs_program_new() -> *mut Program {
    Box::into_raw(Box::new(Program::empty()))
}

/// # Safety
///
/// See the crate. `program` is not used afterwards.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_program_free(program: *mut Program) {
    // SAFETY: it is from `protoc_rs_program_new`.
    drop(unsafe { Box::from_raw(program) });
}

/// # Safety
///
/// See the crate. The context of the generator is valid until the program is
/// freed.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_program_add_generator(
    program: &mut Program,
    generator: CallerGenerator,
) {
    // SAFETY: the texts and arrays are valid during the call.
    let custom = unsafe {
        let files = FileDescriptorSet::from_bytes(generator.feature_files.get());
        let names = slice(generator.feature_names, generator.feature_count).iter();
        CustomGenerator {
            flag: generator.flag.text(),
            option_flag: Some(generator.option_flag.text()).filter(|flag| !flag.is_empty()),
            help: generator.help.text(),
            supported_features: generator.supported_features,
            minimum_edition: Edition(generator.minimum_edition),
            maximum_edition: Edition(generator.maximum_edition),
            features: FeatureExtensions {
                files: files.unwrap_or_default().file,
                names: names
                    .map(|name| Some(name.text()).filter(|name| !name.is_empty()))
                    .collect(),
            },
            generate: Box::new(move |request| generator.run(&request)),
        }
    };
    program.add_generator(custom);
}

/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_program_allow_plugins(program: &mut Program, prefix: Bytes) {
    // SAFETY: valid during the call.
    program.allow_plugins(unsafe { prefix.text() });
}

/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_program_set_version_info(program: &mut Program, text: Bytes) {
    // SAFETY: valid during the call.
    program.set_version_info(unsafe { text.text() });
}

/// Returns the exit code.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_program_run(
    program: &Program,
    arguments: *const Bytes,
    argument_count: usize,
) -> i32 {
    count(Area::CommandLine);
    // SAFETY: valid during the call.
    let arguments: Vec<String> = unsafe {
        let arguments = slice(arguments, argument_count).iter();
        arguments.map(|argument| argument.text()).collect()
    };
    let is_ok = program.run(&arguments);
    let is_flushed = std::io::stdout().flush().is_ok();
    i32::from(!(is_ok && is_flushed))
}

/// Runs a generator of this library, given by its flag such as `--cpp_out`.
/// `result` gets a `CodeGeneratorResponse` or an error text.
///
/// # Safety
///
/// See the crate.
#[no_mangle]
pub unsafe extern "C" fn protoc_rs_generate(flag: Bytes, request: Bytes, result: Sink) -> bool {
    count(Area::Generator);
    // SAFETY: valid during the call.
    let (flag, request) = unsafe { (flag.text(), request.get()) };
    let response = CodeGeneratorRequest::from_bytes(request)
        .map_err(|error| format!("Invalid request: {error:?}"))
        .and_then(|request| protoc_rs_compiler::generate(&flag, request))
        .and_then(|response| match response.error {
            Some(error) if !error.is_empty() => Err(error),
            _ => Ok(response),
        });
    // SAFETY: the sink is valid.
    unsafe {
        match &response {
            Ok(response) => result.set(&response.to_bytes()),
            Err(error) => result.set(error.as_bytes()),
        }
    }
    response.is_ok()
}
