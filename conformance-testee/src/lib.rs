//! Answers the requests of the conformance tests of Protobuf.

pub mod testee;

/// The messages of the tests, in modules like their packages.
mod messages {
    #![allow(clippy::all, unreachable_patterns, unused_imports, unused_variables)]

    pub use protoc_rs_wkt::google;

    include!(concat!(env!("OUT_DIR"), "/messages.rs"));
}

pub use messages::{conformance, google, protobuf_test_messages};
