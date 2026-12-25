<!-- agent-updated: 2026-12-25T14:55:21Z -->
# Runtime Architecture

## Overview

protobuf-rs has two Rust backends of its own, next to the generators that `protoc` has too (see [protoc-compatibility.md](protoc-compatibility.md)): the original **prost backend** (`--prost_out`) and the **runtime backend** (`--runtime_out`). The runtime backend owns the entire stack -- wire format, message traits, type-safe enums, zero-copy views, and serialization -- instead of depending on prost.

## Crate Map

```
protobuf-rs workspace
├── schema/          # IR types (FieldDescriptorProto, etc.) -- shared by both backends
├── parser/          # Tokenizer and parser, ported from protoc
├── analyzer/        # Import resolution, type resolution, validation, WKT embedding
├── generator/       # What the ported protoc generators share
├── generators/      # The generators of protoc, one crate per language
├── codegen/         # The other generators
│   ├── rust_gen.rs           # Prost-compatible backend (--prost_out)
│   ├── rust_gen_runtime.rs   # Runtime backend (--runtime_out)
│   └── runtime_model.rs      # What the runtime backend knows of each message
├── compiler/        # CLI binary (protoc-rs)
├── runtime/         # protoc-rs-runtime: wire format, Message trait, views, JSON
├── wkt/             # protoc-rs-wkt: pre-generated WKTs (Timestamp, Any, Status, etc.)
├── annotator/       # Binary protobuf walker (annotates wire data)
├── proto-gen/       # Random .proto schema + data generator (testing)
├── conformance/     # Real-world .proto conformance tests
├── conformance-testee/ # Program for the official conformance tests
├── fuzz/            # Fuzzing targets (4 targets, requires nightly)
├── wasm-api/        # WASM bindings for browser compilation
└── test-utils/      # Shared test helpers
```

## Runtime Crate Modules

```
protoc-rs-runtime/
├── wire.rs            # Varint (single-byte fast path), fixed32/64, tags, zigzag,
│                      # field skipping, packed encode/decode helpers
├── codec.rs           # One type per kind of value: Sint32, Str, Delimited<M>, Group<M>, ...
├── field.rs           # Reads, sizes and writes fields with those types
├── extension.rs       # Extension<C>, RepeatedExtension<C>: typed access to unknown fields
├── required.rs        # Paths of required fields that are not set
├── json/              # The JSON format of Protobuf, well-known types, TypeRegistry
├── message.rs         # Message trait: compute_size, write_to, merge_field, clear
│                      # Free functions: encode(), decode(), decode_with_options()
│                      # DecodeOptions: recursion_limit, max_message_size, allow_partial
├── cached_size.rs     # CachedSize (AtomicU32 Relaxed) for two-pass O(n) serialization
├── enumeration.rs     # Enumeration trait + EnumValue<E> (Known/Unknown)
│                      # Serde: Known -> string name, Unknown -> i32
├── message_field.rs   # MessageField<T> wrapping Option<Box<T>>
│                      # Deref to static default instance when unset (via DefaultInstance)
├── unknown_fields.rs  # UnknownFields: preserves all 5 wire types including nested groups
├── view.rs            # MessageView<'a> trait for zero-copy decode
│                      # decode_view()
├── error.rs           # DecodeError enum
└── lib.rs             # Feature flags: std (default), json
```

## Generated Code Shape

For a message like:
```protobuf
message Person {
  string name = 1;
  int32 id = 2;
  Status status = 3;
  Inner inner = 4;
}
```

The runtime codegen produces:

### Owned type
```rust
#[derive(Clone, PartialEq)]
pub struct Person {
    pub name: ::std::string::String,
    pub id: i32,
    pub status: protoc_rs_runtime::EnumValue<Status>,
    pub inner: protoc_rs_runtime::MessageField<Inner>,
    pub _cached_size: protoc_rs_runtime::CachedSize,
    pub _unknown_fields: protoc_rs_runtime::UnknownFields,
}
impl protoc_rs_runtime::Message for Person { ... }
unsafe impl protoc_rs_runtime::DefaultInstance for Person { ... }
```

### View type (zero-copy)
```rust
pub struct PersonView<'a> {
    pub name: &'a str,          // borrows from wire buffer
    pub id: i32,
    pub status: protoc_rs_runtime::EnumValue<Status>,
    pub inner: ::core::option::Option<::std::boxed::Box<InnerView<'a>>>,
    pub _phantom: ::std::marker::PhantomData<&'a ()>,
}
impl<'a> protoc_rs_runtime::view::MessageView<'a> for PersonView<'a> { ... }
```

## Key Design Decisions

### Fully-qualified paths in generated code
All generated code uses `::core::option::Option`, `::std::string::String`,
`protoc_rs_runtime::EnumValue`, etc. instead of `use protoc_rs_runtime::*`.
This prevents name collisions when proto types are named `Option`, `EnumValue`,
`String`, etc. (as in `google.protobuf.Option`).

### Two-pass serialization
`compute_size()` caches sizes in `CachedSize` (AtomicU32), then `write_to()`
reads cached sizes for length prefixes. Both passes are O(n). Without caching,
nested messages cause O(depth^2) size computation.

### Generated code only names codecs
For each field the generated code has one call such as
`field.repeated::<protoc_rs_runtime::codec::Sint32>(&mut self.values)`. Closed
enums, packed values, groups and fields with another wire type than the schema
says are handled once, in `field.rs`. Fields with an unexpected wire type and
numbers that a closed enum does not have go to the unknown fields.

### Features come from the descriptor pool
The generator builds the `DescriptorPool` of the analyzer, which resolves the
features of every single field and enum as `protoc` does. `runtime_model.rs`
turns that into the shape of the Rust fields. There is no check of the syntax.

### Set and unset messages differ
A `MessageField` that is set to an empty message is not equal to an unset one,
since they are encoded differently.

### Input is not trusted
All lengths are checked before they are used, and messages, groups, unknown
groups, map entries and JSON values count against `recursion_limit`.

## Performance

Benchmark results (from `cargo bench -p protoc-rs-runtime`):

| Operation | Time |
|---|---|
| varint decode (1 byte) | 1.6 ns |
| varint decode (10 bytes) | 7.5 ns |
| message encode (~350 bytes) | 77 ns |
| message decode (owned) | 184 ns |
| message decode (view, zero-copy) | 83 ns (2.2x faster) |
| compute_size | 12 ns |

## Testing

- Unit tests in `runtime` and `codegen`.
- `compiler/tests/runtime_*`: generate code, compile it in a temporary project
  and run it.
- `conformance-testee`: the official conformance tests. `run.sh` runs the
  official program and records its requests with our answers;
  `tests/recorded_cases.rs` checks them without it. `tests/generated_code.rs`
  compares views with messages, damages the recorded messages, and tests what
  the official suite does not: `required` fields, defaults, extensions, depth.
- Four fuzz targets.
