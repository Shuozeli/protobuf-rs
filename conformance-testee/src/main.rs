//! Program for `conformance_test_runner` of Protobuf.
//!
//! The runner sends requests to the standard input and reads the answers from
//! the standard output. If the environment variable `CONFORMANCE_RECORD` has
//! the name of a file, the requests and answers are added to it. See `run.sh`.

use std::fs::OpenOptions;
use std::io;

use protoc_rs_conformance_testee::conformance::{ConformanceRequest, ConformanceResponse};
use protoc_rs_conformance_testee::testee::{read_message, write_message, Testee};
use protoc_rs_runtime::{decode, encode};

fn main() -> io::Result<()> {
    let testee = Testee::new();
    let mut record = match std::env::var_os("CONFORMANCE_RECORD") {
        Some(name) => Some(OpenOptions::new().append(true).create(true).open(name)?),
        None => None,
    };
    let mut input = io::stdin().lock();
    let mut output = io::stdout().lock();
    while let Some(request_bytes) = read_message(&mut input)? {
        let request: ConformanceRequest = decode(&request_bytes).map_err(io::Error::other)?;
        let response = encode(&ConformanceResponse {
            result: Some(testee.answer(&request)),
            ..Default::default()
        });
        write_message(&mut output, &response)?;
        if let Some(record) = &mut record {
            write_message(record, &request_bytes)?;
            write_message(record, &response)?;
        }
    }
    Ok(())
}
