#!/bin/sh
# Runs the official conformance tests of Protobuf with the Rust runtime.
#
# The argument is the program `conformance_test_runner`, which the C++ sources
# of Protobuf build with `cmake -Dprotobuf_BUILD_CONFORMANCE=ON`. The requests
# and answers are written to `cases.bin`, for the tests of this crate.
set -eu
if [ $# -ne 1 ]; then
    echo "usage: $0 path/to/conformance_test_runner" >&2
    exit 2
fi
runner=$(realpath "$1")
cd "$(dirname "$0")/.."
cargo build --release -p protoc-rs-conformance-testee
output=$(mktemp -d)
rm -f testdata/conformance/cases.bin
CONFORMANCE_RECORD=$(pwd)/testdata/conformance/cases.bin
export CONFORMANCE_RECORD
"$runner" --enforce_recommended --maximum_edition UNSTABLE \
    --failure_list conformance-testee/failures.txt --output_dir "$output" \
    "${CARGO_TARGET_DIR:-target}/release/protoc-rs-conformance-testee"
