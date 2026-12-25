<!-- agent-updated: 2026-12-25T20:02:49Z -->
# Compatibility with protoc

`protoc-rs` is meant to replace the official `protoc` 37.1 (runtime version
7.37.1) without any C++ code in the program. The same command line should give
the same files, messages and exit code. This page says what that covers, how it
is checked and where the two programs differ on purpose.

## What is covered

- All command line flags of `protoc`, argument files (`@file`), and import
  paths with `-I virtual=disk`
- proto2, proto3 and editions 2023, 2024 and 2026, with all errors and warnings
- Descriptor sets (`-o`, `--descriptor_set_in`, `--include_imports`,
  `--include_source_info`, `--retain_options`)
- `--encode`, `--decode`, `--decode_raw`, `--print_free_field_numbers`,
  `--dependency_out`, `--edition_defaults_out`
- Plugins (`--plugin`, `--NAME_out`, `--NAME_opt`, insertion points)
- All built-in code generators: C++, C#, Java, Kotlin, Objective-C, PHP, Python,
  pyi, Ruby, RBS and Rust (upb and C++ kernels)

The generated code needs the official runtime library of its language in the
version that belongs to protoc 37.1.

## Other generators

These flags do not exist in `protoc`:

| Flag | Output |
|---|---|
| `--prost_out` | Rust types for `prost` |
| `--ts_out`, `--nodejs_out` | TypeScript interfaces |
| `--dataclass_out` | Python dataclasses |

If `--plugin=protoc-gen-NAME=PATH` is given for one of them, the plugin is used.

Some names have changed because `protoc` uses them for something else:

| Before | Now |
|---|---|
| `--rust_out` | `--prost_out` |
| `--python_out` | `--dataclass_out` |

`--runtime_out` and the crates `protoc-rs-runtime` and `protoc-rs-wkt` have been
removed. Use [buffa](https://github.com/anthropics/buffa), which is pure Rust too,
or another library of the list in the [README](../README.md#rust-code).

As with `protoc`, the output directory must exist.

## How it is checked

1. **Recorded cases** in `testdata/official`, run by
   `compiler/tests/official_test.rs`: files, source snippets, descriptor sets and
   text messages with the results of the official program.
   `scripts/update_official_cases.py` records them again.
2. **Snapshots** of the official output for every generator, in
   `compiler/tests/languages`.
3. **Comparison on many files** with `scripts/compare_with_protoc.py`. It runs
   both programs on every `.proto` file of a directory with one project per
   subdirectory:

   ```bash
   scripts/compare_with_protoc.py path/to/protoc target/release/protoc-rs projects --out cpp_out --out java_out=lite
   ```

4. **The C++ tests of protobuf itself**, linked with this compiler in place of the
   C++ code: all 6,461 pass, as with the official library. 1,753 of them use the
   compiler, the others test the C++ runtime. See [cpp-api.md](cpp-api.md).

5. **Rust libraries**: `compiler/tests/rust_libraries_test.rs` uses the program in
   place of `protoc` for `buffa-build`, `prost-build` and `google-protobuf`, and
   reads with each library what another one has written.

Results of the last comparison with the released `protoc` 37.1:

- 478 `.proto` files of the upstream repository and 18,691 files from about 150
  public repositories; 16,918 of the latter compile with `protoc`
- Descriptor sets: no difference in any file that `protoc` accepts, and no file
  that only `protoc-rs` rejects
- Every generator with its default options, on the upstream files and the 16,918
  that compile: no difference. Rust was compared with
  `experimental-codegen=enabled` for both kernels.
- Every generator with several files in one call (1,568 calls with up to 40 files
  each): no difference
- C++, Java and Kotlin with `lite`, and C++ with `annotate_headers`, on all of
  these files: no difference
- The other generator options were compared on the upstream files, some of them
  also on a part of the public files

"No difference" includes files that both programs reject with the same message.
Files on which `protoc` itself crashes cannot be compared. With the Rust
generator this is common: `protoc` crashes if an imported file is not generated in
the same call and has no entry in `crate_mapping`.

Apart from the Rust test above, the generated code was compared as text and not
compiled or run: code that is identical to the output of `protoc` also behaves the same.

## Known differences

- `--notices` prints the license of this program. `protoc` prints the licenses of
  the C++ libraries in it, which this program does not have.
- `--help` also lists the generators that `protoc` does not have.
- `google/rpc/status.proto` and `google/rpc/error_details.proto` are built in, so
  they can be imported without an import path. `protoc` does not have them.
- Built-in files are not listed in `--dependency_out`, because they are not files
  on the disk.
- Bytes that are not UTF-8 in text options and messages become U+FFFD.
- Where `protoc` crashes, for example on some Rust and Objective-C inputs, this
  program prints an error.
- The order of some output is random in `protoc`, such as warnings about unused
  imports or the parts of PHP's `aggregate_metadata`. Here it is fixed.
- The message for options that could not be parsed has less detail.
- A few messages of `protoc` about files that cannot be written do not end with a
  line break. Here all of them do.
- Not supported: `annotate_code` (Java, Kotlin) and
  `annotation_guard_name` with `annotation_pragma_name` (Objective-C). They
  write metadata for source indexers and give an error here.
