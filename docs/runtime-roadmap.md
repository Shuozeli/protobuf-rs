<!-- agent-updated: 2026-12-25T14:55:21Z -->
# Runtime Roadmap

## Completed (Phases 1-5)

### Phase 1: Runtime Foundation
- [x] Wire format encode/decode (varint fast path, fixed, tags, zigzag, groups)
- [x] `Message` trait (compute_size, write_to, merge_field, clear)
- [x] `CachedSize` (AtomicU32 Relaxed, transparent eq/hash)
- [x] `EnumValue<E>` (Known/Unknown, serde string/int)
- [x] `MessageField<T>` (Option<Box<T>> with static default deref)
- [x] `UnknownFields` (round-trip for all 5 wire types)

### Phase 2: Codegen Integration
- [x] Runtime-backed codegen (`rust_gen_runtime.rs`)
- [x] Zero-copy view types (`FooView<'a>` with `&str`/`&[u8]`)

### Phase 3: Features
- [x] Proto3 JSON via serde (optional `json` feature)
- [x] Editions feature resolution (proto2/proto3/2023/2024 as presets)

### Phase 4: Hardening
- [x] 4 fuzz targets
- [x] `no_std + alloc` support
- [x] Criterion benchmarks (2.2x view decode speedup)

### Phase 5: End-to-End
- [x] `--runtime_out` CLI flag
- [x] Packed repeated field decode
- [x] 4 end-to-end integration tests
- [x] `protoc-rs-wkt` crate (12 well-known types)
- [x] Name collision fix (fully-qualified paths in generated code)

## Phase 6: Production Readiness

### Completed

- [x] Packed repeated encoding in codegen (proto3 default, gated on `features.packed_by_default`)
- [x] `From<FooView<'a>> for Foo` conversion (view-to-owned, handles boxed nested messages)
- [x] Conformance tests (simple, upstream_enums, upstream_nested, upstream_parent)
- [x] Boxed view message fields (`Option<Box<FooView<'a>>>`) to handle recursive types
- [x] Numeric enum variant names prefixed with `_` when starting with digit
- [x] Fully-qualified `Result`/`Ok`/`Err` in generated code (prevents `google.protobuf.Result`-style collisions)
- [x] Deterministic map encoding (`BTreeMap` instead of `HashMap`)
- [x] Proto2 custom default values (`[default = 42]`)
- `protoc-rs-build` crate (build.rs helper for compile-time codegen): built, later removed
- [x] Extension support (ExtensionDescriptor + MessageExtensionDescriptor with typed accessors)
- [x] gRPC service generation (server traits + client stubs with runtime Message types)

- [x] Groups, `DELIMITED` encoding, closed enums and features on single fields
- [x] Errors for missing `required` fields
- [x] Official JSON format, with well-known types, `Any` and custom enum names
- [x] Official conformance tests (`conformance-testee`)

### Open

- Text format.
- Check extensions while decoding, with a registry in `DecodeOptions`.
- Keep strings of proto2 that are not UTF-8.
- Client and server code for a gRPC library. The generated traits do not
  depend on one.

## Architecture Notes for Future Work

### Codegen string generation pattern
The codegen uses `CodeWriter` to emit Rust source as strings. All runtime type
references must be fully-qualified (`protoc_rs_runtime::CachedSize`, not `CachedSize`)
to prevent name collisions with proto types. See `docs/runtime-architecture.md`.

### Testing pattern
- **Unit tests**: In each module's `#[cfg(test)]` block
- **Compile-check tests**: `compiler/tests/runtime_codegen_compile_test.rs` -- generates code
  in temp Cargo project, runs `cargo check`
- **E2E tests**: `compiler/tests/runtime_e2e_test.rs` -- generates code, compiles, runs
  assertions in generated binary via `cargo run`
- **Serde tests**: Gated behind `#[cfg(feature = "json")]`

### WKT regeneration
The files in `wkt/src/google` are generated code. `wkt/regenerate.sh` writes
them again.

### Key files to read first
1. `runtime/src/field.rs`, `runtime/src/codec.rs` -- how fields are read and written
2. `runtime/src/message.rs` -- Message trait definition
3. `runtime/src/wire.rs` -- wire format primitives
4. `codegen/src/rust_gen_runtime.rs` -- the codegen
5. `codegen/src/runtime_model.rs` -- from the descriptor pool to Rust fields
6. `compiler/tests/runtime_e2e_test.rs` -- how e2e tests work
