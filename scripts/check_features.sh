#!/bin/bash
# Checks the crate without code generators and with each of them on its own.

set -euo pipefail

cd "$(dirname "$0")/.."

check() {
    echo "== ${1:-no features}"
    cargo clippy --quiet --package protoc-rs --no-default-features --features "$1" -- -D warnings
}

check ""
for feature in cpp csharp dataclass java kotlin objc php prost python ruby rust typescript; do
    check "$feature"
done
