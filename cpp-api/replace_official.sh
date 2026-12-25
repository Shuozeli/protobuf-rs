#!/usr/bin/env bash
# Makes copies of the official libraries in which protoc-rs does the work of
# `protoc`.
#
# usage: replace_official.sh BUILD SOURCE RUST_LIBRARY OUTPUT
#
#   BUILD         build directory of the official CMake project
#   SOURCE        its source directory
#   RUST_LIBRARY  libprotoc_rs_cpp_api.a, from `cargo build -p protoc-rs-cpp-api`
#   OUTPUT        directory for libprotobuf.a and libprotoc.a
#
# CXX, CXXFLAGS, AR and OBJCOPY are used if they are set.
set -euo pipefail

build=$(realpath "$1")
source=$(realpath "$2")
rust_library=$(realpath "$3")
output=$4
glue=$(realpath "$(dirname "$0")/cpp")
ar=${AR:-ar}
objcopy=${OBJCOPY:-objcopy}

mkdir -p "$output/glue"
output=$(realpath "$output")

# Objects that have no part in the new libraries.
removed_from_protobuf='/(io/tokenizer|compiler/parser|compiler/importer)\.cc\.o$'
removed_from_protoc='/compiler/(command_line_interface|retention|zip_writer|cpp/generator|csharp/csharp_generator|java/generator|kotlin/generator|objectivec/generator|php/php_generator|python/generator|python/pyi_generator|ruby/ruby_generator|ruby/rbs_generator|rust/generator)\.cc\.o$'

# The official descriptor pool goes on with the official code: it makes the
# descriptor objects of files that protoc-rs has checked.
cat > "$output/glue/renamed_symbols" <<'SYMBOLS'
_ZN6google8protobuf14DescriptorPool9BuildFileERKNS0_19FileDescriptorProtoE protoc_rs_official_build_file
_ZN6google8protobuf14DescriptorPool25BuildFileCollectingErrorsERKNS0_19FileDescriptorProtoEPNS1_14ErrorCollectorE protoc_rs_official_build_file_collecting_errors
SYMBOLS
objects=$build/CMakeFiles/libprotobuf.dir/src/google/protobuf
nm --defined-only "$objects/feature_resolver.cc.o" |
  sed -nE 's/^[0-9a-f]+ T (_Z[^ ]*(FeatureResolver|GetEditionFeatureSetDefaults)[^ ]*)$/\1 protoc_rs_official_\1/p' \
    >> "$output/glue/renamed_symbols"
for name in descriptor feature_resolver; do
  "$objcopy" --redefine-syms="$output/glue/renamed_symbols" \
    "$objects/$name.cc.o" "$output/glue/official_$name.cc.o"
done

pids=()
for file in "$glue"/*.cc; do
  ${CXX:-c++} -std=c++17 ${CXXFLAGS:--O1} -Wall -Wextra -Werror \
    -Wno-unused-parameter -I"$glue" -isystem "$source/src" \
    -isystem "$source/third_party/utf8_range" \
    -isystem "$build/_deps/absl-src" -isystem "${ABSL_SOURCE:-$build}" \
    -c "$file" -o "$output/glue/$(basename "$file").o" &
  pids+=($!)
done
for pid in "${pids[@]}"; do wait "$pid"; done

rm -f "$output/libprotobuf.a" "$output/libprotoc.a"
find "$build/CMakeFiles/libprotobuf.dir" -name '*.o' |
  grep -vE "$removed_from_protobuf|/protobuf/(descriptor|feature_resolver)\.cc\.o$" |
  sort | xargs "$ar" qc "$output/libprotobuf.a"
"$ar" qs "$output/libprotobuf.a" "$output"/glue/official_*.o \
  "$output"/glue/{tokens,descriptor_pool,importer}.cc.o
find "$build/CMakeFiles/libprotoc.dir" -name '*.o' |
  grep -vE "$removed_from_protoc" | sort | xargs "$ar" qc "$output/libprotoc.a"
"$ar" qs "$output/libprotoc.a" \
  "$output"/glue/{command_line_interface,generators,options}.cc.o

# Programs need the library after the two archives.
cp "$rust_library" "$output/libprotoc_rs_cpp_api.a"
