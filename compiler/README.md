# protoc-rs

A drop-in replacement for `protoc` 37.1, the [Protocol Buffers](https://protobuf.dev/) compiler, in pure Rust: the same flags, the same messages and the same output, without `protoc` or any C++ code.

```bash
cargo install protoc-rs
protoc-rs -I src --java_out=out file.proto
```

- proto2, proto3 and editions 2023, 2024 and 2026
- All generators of `protoc`: C++, C#, Java, Kotlin, Objective-C, PHP, Python, pyi, Ruby, RBS and Rust
- Plugins, descriptor sets, `--encode` and `--decode`
- Generators that `protoc` does not have: `--prost_out`, `--ts_out` and `--dataclass_out`

## With buffa or prost

`buffa-build` and `prost-build` run the program in the environment variable `PROTOC`:

```bash
PROTOC=$(which protoc-rs) cargo build
```

## Features

Each code generator has a Cargo feature: `cpp`, `csharp`, `java`, `kotlin`, `objc`, `php`, `python`, `ruby`, `rust`, `prost`, `typescript` and `dataclass`. All are on by default. To build a smaller program:

```bash
cargo install protoc-rs --no-default-features --features java,prost
```

Without features, the program still checks `.proto` files, writes descriptor sets and runs plugins. This is all that `buffa-build` and `prost-build` need.

## More

- [How it is compared with `protoc`, and the known differences](https://github.com/Shuozeli/protobuf-rs/blob/main/docs/protoc-compatibility.md)
- [Source code](https://github.com/Shuozeli/protobuf-rs)

The library of this crate is made for the program and may change in any release.
