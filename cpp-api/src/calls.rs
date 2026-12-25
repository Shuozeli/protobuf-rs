//! Counts how often C++ code uses this library, so that a test run can show
//! which tests depend on it.

use std::sync::atomic::{AtomicU64, Ordering};

/// Parts of the library, numbered as `ProtocRsArea` in `cpp/protoc_rs.h`.
#[derive(Clone, Copy)]
pub enum Area {
    Tokenizer,
    Parser,
    DescriptorPool,
    Importer,
    SourceTree,
    CommandLine,
    Generator,
    Retention,
    Features,
    /// Files that only the official descriptor pool checks.
    OfficialPool,
}

const AREA_COUNT: usize = 10;

static CALLS: [AtomicU64; AREA_COUNT] = [const { AtomicU64::new(0) }; AREA_COUNT];

pub fn count(area: Area) {
    CALLS[area as usize].fetch_add(1, Ordering::Relaxed);
}

/// Calls so far in an area, or 0 for an unknown one.
pub fn calls(area: usize) -> u64 {
    CALLS
        .get(area)
        .map_or(0, |count| count.load(Ordering::Relaxed))
}
