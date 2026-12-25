<!-- agent-updated: 2026-12-25T18:12:48Z -->
# Documentation

| Document | Contents | Update when |
|---|---|---|
| [protoc-compatibility.md](protoc-compatibility.md) | What works like `protoc`, how it is checked, known differences | a flag, generator or check changes, or the supported version of `protoc` |
| [cpp-api.md](cpp-api.md) | The C++ library API on top of this compiler, and the results of upstream's C++ tests | `cpp-api/` or the supported version of `protoc` changes, or the tests run again |
| [test-gap-analysis.md](test-gap-analysis.md) | Which upstream C++ unit tests have a Rust counterpart | tests from upstream are added |
| [code-quality-findings.md](code-quality-findings.md) | Results of code reviews | a finding is fixed or added |
| [library-crates.md](library-crates.md) | The README on crates.io of all crates but `protoc-rs` | the crates are used in another way |
| [releasing.md](releasing.md) | How to publish on crates.io | the published crates or the steps change |
