//! The types of the C interface. `cpp/protoc_rs.h` declares the same ones.

use protoc_rs::analyzer::Severity;
use protoc_rs::parser::ErrorLocation;
use std::ffi::c_void;

/// Bytes that belong to the caller.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Bytes {
    data: *const u8,
    size: usize,
}

impl Bytes {
    /// # Safety
    ///
    /// `data` must be valid for `size` bytes during `'a`, unless `size` is 0.
    pub unsafe fn get<'a>(self) -> &'a [u8] {
        if self.size == 0 {
            return &[];
        }
        // SAFETY: as promised by the caller.
        unsafe { std::slice::from_raw_parts(self.data, self.size) }
    }

    /// # Safety
    ///
    /// As for [`get`](Self::get).
    pub unsafe fn text(self) -> String {
        // SAFETY: as promised by the caller.
        String::from_utf8_lossy(unsafe { self.get() }).into_owned()
    }
}

impl From<&[u8]> for Bytes {
    fn from(bytes: &[u8]) -> Self {
        Self {
            data: bytes.as_ptr(),
            size: bytes.len(),
        }
    }
}

impl From<&str> for Bytes {
    fn from(text: &str) -> Self {
        text.as_bytes().into()
    }
}

/// Takes a result, such as a `std::string`.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct Sink {
    context: *mut c_void,
    write: unsafe extern "C" fn(*mut c_void, Bytes),
}

impl Sink {
    /// Replaces what the sink holds by `bytes`.
    ///
    /// # Safety
    ///
    /// The sink must still be valid.
    pub unsafe fn set(self, bytes: &[u8]) {
        // SAFETY: the caller promises that `context` fits `write`, which copies
        // the bytes.
        unsafe { (self.write)(self.context, bytes.into()) };
    }
}

extern "C" fn write_to_vec(context: *mut c_void, bytes: Bytes) {
    // SAFETY: only `with_sink` uses this function, with a vector that lives
    // during the call. The bytes are valid as for all callbacks.
    unsafe {
        let target = &mut *context.cast::<Vec<u8>>();
        target.clear();
        target.extend_from_slice(bytes.get());
    }
}

/// Lets a callback fill a sink and returns its content.
pub fn with_sink<T>(fill: impl FnOnce(Sink) -> T) -> (T, Vec<u8>) {
    let mut content = Vec::new();
    let sink = Sink {
        context: (&raw mut content).cast(),
        write: write_to_vec,
    };
    let result = fill(sink);
    (result, content)
}

/// Numbers of `DescriptorPool::ErrorCollector::ErrorLocation`.
pub fn location_number(location: ErrorLocation) -> i32 {
    match location {
        ErrorLocation::Name => 0,
        ErrorLocation::Number => 1,
        ErrorLocation::Type => 2,
        ErrorLocation::Extendee => 3,
        ErrorLocation::DefaultValue => 4,
        ErrorLocation::InputType => 5,
        ErrorLocation::OutputType => 6,
        ErrorLocation::OptionName => 7,
        ErrorLocation::OptionValue => 8,
        ErrorLocation::Import => 9,
        ErrorLocation::Editions => 10,
        ErrorLocation::Symbol => 11,
        ErrorLocation::Other => 12,
    }
}

/// A message about a position in a file.
#[repr(C)]
pub struct SourceMessage {
    pub file: Bytes,
    pub text: Bytes,
    pub line: i32,
    pub column: i32,
    pub is_warning: bool,
}

/// Receives messages in order.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct SourceReporter {
    context: *mut c_void,
    report: unsafe extern "C" fn(*mut c_void, *const SourceMessage),
}

impl SourceReporter {
    /// # Safety
    ///
    /// The reporter must still be valid.
    pub unsafe fn report(self, message: &SourceMessage) {
        // SAFETY: the caller promises that `context` fits `report`.
        unsafe { (self.report)(self.context, message) };
    }
}

/// A position that messages about an element refer to.
#[repr(C)]
pub struct ElementPosition {
    /// Field numbers and indexes in `FileDescriptorProto`.
    pub path: *const i32,
    pub path_size: usize,
    pub location: i32,
    /// Only for `location` `IMPORT`.
    pub import: Bytes,
    pub line: i32,
    pub column: i32,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct PositionReporter {
    context: *mut c_void,
    report: unsafe extern "C" fn(*mut c_void, *const ElementPosition),
}

impl PositionReporter {
    /// # Safety
    ///
    /// The reporter must still be valid.
    pub unsafe fn report(self, position: &ElementPosition) {
        // SAFETY: the caller promises that `context` fits `report`.
        unsafe { (self.report)(self.context, position) };
    }
}

/// A message about an element of a file.
#[repr(C)]
pub struct ElementMessage {
    pub file: Bytes,
    pub element: Bytes,
    pub path: *const i32,
    pub path_size: usize,
    pub location: i32,
    pub is_warning: bool,
    pub text: Bytes,
}

#[repr(C)]
#[derive(Clone, Copy)]
pub struct ElementReporter {
    context: *mut c_void,
    report: unsafe extern "C" fn(*mut c_void, *const ElementMessage),
}

impl ElementReporter {
    /// # Safety
    ///
    /// The reporter must still be valid.
    pub unsafe fn report(self, message: &ElementMessage) {
        // SAFETY: the caller promises that `context` fits `report`.
        unsafe { (self.report)(self.context, message) };
    }
}

/// A file that the user named, not only an import.
#[repr(C)]
#[derive(Clone, Copy)]
pub struct DirectInput {
    pub name: Bytes,
    pub unused_import_is_error: bool,
}

impl DirectInput {
    pub fn severity(self) -> Severity {
        match self.unused_import_is_error {
            true => Severity::Error,
            false => Severity::Warning,
        }
    }
}

/// An array that belongs to the caller.
///
/// # Safety
///
/// `data` must be valid for `size` elements during `'a`, unless `size` is 0.
pub unsafe fn slice<'a, T>(data: *const T, size: usize) -> &'a [T] {
    if size == 0 {
        return &[];
    }
    // SAFETY: as promised by the caller.
    unsafe { std::slice::from_raw_parts(data, size) }
}
