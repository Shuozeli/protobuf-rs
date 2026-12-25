//! The C++ library API of `protoc` on top of this compiler: `io::Tokenizer`,
//! `compiler::Parser`, `Importer`, `CommandLineInterface`, the code generators,
//! and the checks of `DescriptorPool` and `FeatureResolver`.
//!
//! This crate has the C interface. The C++ side is in `cpp`: it defines the
//! functions that the official headers declare. `docs/cpp-api.md` says how to
//! use it. The program `protoc-rs` does not need this crate.
//!
//! # Safety
//!
//! All functions are only for the C++ glue, which keeps to `cpp/protoc_rs.h`:
//!
//! - every pointer is valid for the type that it has, during the call;
//! - `Bytes`, `Sink`, reporters and the callbacks in other types are valid
//!   during the call, and callbacks do not throw.

#![deny(unsafe_op_in_unsafe_fn)]

mod calls;
mod element_names;
mod ffi;
mod importer;
mod options;
mod pool;
mod program;
mod tokens;

/// Counts a file that is left to the official descriptor pool.
#[no_mangle]
pub extern "C" fn protoc_rs_count_official_pool() {
    calls::count(calls::Area::OfficialPool);
}

/// Number of calls so far in an area of the library, see `ProtocRsArea`.
#[no_mangle]
pub extern "C" fn protoc_rs_calls(area: usize) -> u64 {
    calls::calls(area)
}
