#!/bin/sh
# Generates the source files of this crate again.
set -eu
cd "$(dirname "$0")/.."
output=$(mktemp -d)
protos=analyzer/src/well_known_protos
cargo run --release -p protoc-rs-compiler -- -I "$protos" \
    --runtime_out="$output" --runtime_opt=json=json \
    google/protobuf/any.proto \
    google/protobuf/api.proto \
    google/protobuf/duration.proto \
    google/protobuf/empty.proto \
    google/protobuf/field_mask.proto \
    google/protobuf/source_context.proto \
    google/protobuf/struct.proto \
    google/protobuf/timestamp.proto \
    google/protobuf/type.proto \
    google/protobuf/wrappers.proto \
    google/rpc/error_details.proto \
    google/rpc/status.proto
mv "$output/google.protobuf.rs" wkt/src/google/protobuf.rs
mv "$output/google.rpc.rs" wkt/src/google/rpc.rs
rmdir "$output"
rustfmt wkt/src/google/protobuf.rs wkt/src/google/rpc.rs
