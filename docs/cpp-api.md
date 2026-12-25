<!-- agent-updated: 2026-12-25T04:00:00Z -->
# C++ Library

`cpp-api/` puts this compiler behind the C++ API of `protoc`: `io::Tokenizer`,
`compiler::Parser`, `Importer`, `CommandLineInterface`, the code generators and
the checks of `DescriptorPool`. C++ programs that use these classes can be linked
with it, without a change to them.

It exists mainly to run the C++ tests of protobuf against this compiler: the
unchanged tests of protobuf 37.1 have the same results with it as with the
official library. The program `protoc-rs` does not need it and has no C++ code.

## What is from where

| Part | With this library |
|---|---|
| `io::Tokenizer`, `Parser`, `SourceTree`, `CommandLineInterface`, source retention, feature resolution | Rust |
| All code generators | Rust. The official helper functions, such as those in `cpp/helpers.h`, stay for programs that call them |
| `DescriptorPool::BuildFile`, `Importer` | Rust checks the file and reports the errors. The official code then makes the descriptor objects; if it finds an error in a file that Rust accepts, that is an error too |
| Messages, reflection, wire format, JSON, text format, `io::Printer`, `DescriptorDatabase`, `upb` | official. Text format uses the Rust tokenizer |

The C++ files in `cpp-api/cpp` define functions that the official headers
declare. They convert types and call the C functions of `cpp-api/cpp/protoc_rs.h`.

In these cases only the official code checks a file:

- pools with a database;
- pools with `AllowUnknownDependencies`, without enforced dependencies, or with
  UTF-8 checks turned off;
- weak imports, unless the pool enforces them;
- a file that is already in the pool with the same content;
- an `Importer` with files of extension declarations.

## Use

`cpp-api/replace_official.sh` needs a CMake build of protobuf 37.1. It copies
`libprotobuf.a` and `libprotoc.a` without the parts that Rust replaces, and adds
the C++ files of this crate:

```sh
cargo build --release -p protoc-rs-cpp-api
cpp-api/replace_official.sh <build> <protobuf> \
    target/release/libprotoc_rs_cpp_api.a <output>
```

Programs are compiled with the official headers and linked with the three
archives in `<output>`, as one group (`-Wl,--start-group`). It was tested on
Linux (arm64) with g++ 12 only.

`CppGenerator` only works for the open-source runtime, and the options that
[protoc-compatibility.md](protoc-compatibility.md) lists as not supported give an
error here too.

## Tests

```sh
cmake -S <protobuf> -B <build> -G Ninja -DCMAKE_BUILD_TYPE=Release \
    -DCMAKE_CXX_STANDARD=17 -Dprotobuf_BUILD_TESTS=ON \
    -Dprotobuf_FORCE_FETCH_DEPENDENCIES=ON -Dprotobuf_WITH_ZLIB=OFF
ninja -C <build> tests
cpp-api/tests/run_upstream.py <protobuf> <build> <output>
```

If Abseil is not in `<build>/_deps/absl-src`, set `ABSL_SOURCE` to its source
directory. The script links the objects of the official test program with this
library, runs the official program and the new one, and compares the result of
every test. It also counts which tests call Rust code. CI does not run it.

| | Completed | Skipped | Failed |
|---|---|---|---|
| Official library | 6461 | 18 | 0 |
| This library | 6461 | 18 | 0 |

The skipped tests are the same ones; they skip themselves.

Most of these tests are about the C++ runtime and never use the compiler. 1753
of the 6479 use Rust code, many of them several parts:

| Part | Tests |
|---|---|
| Tokenizer | 1295 |
| Descriptor pool | 939 |
| Features | 508 |
| Parser | 479 |
| Command line | 355 |
| Source retention | 118 |
| Code generators | 104 |
| Source tree | 11 |
| Importer | 9 |

In 13 tests, the official code alone checks at least one file. Pools with a
database are not in that number.

CMake builds these tests with the official `protoc`. Our program writes the same
144 C++ files for them, byte for byte.

Tests that CMake does not build:

| Upstream | Result with this library |
|---|---|
| `rust/generator_test.cc`: 25 tests | pass, run by hand |
| `rust/crate_mapping_unittest.cc`, `enum_test.cc`, `naming_test.cc`, `relative_path_test.cc`: 11 tests | pass, run by hand; they only test the official helper functions |
| `kotlin/annotation_test.cc` | not run: it does not compile in the released sources, and it needs `annotate_code` |
| `src/google/protobuf/json/*_test.cc`, `editions/*_test.cc`, `compiler/cpp/tools/analyze_profile_proto_test.cc` | not run |
