// The code generators of `protoc`.

#include <algorithm>
#include <memory>
#include <string>
#include <vector>

#include "absl/strings/string_view.h"
#include "convert.h"
#include "google/protobuf/compiler/code_generator.h"
#include "google/protobuf/compiler/cpp/generator.h"
#include "google/protobuf/compiler/csharp/csharp_generator.h"
#include "google/protobuf/compiler/java/generator.h"
#include "google/protobuf/compiler/kotlin/generator.h"
#include "google/protobuf/compiler/objectivec/generator.h"
#include "google/protobuf/compiler/php/php_generator.h"
#include "google/protobuf/compiler/plugin.pb.h"
#include "google/protobuf/compiler/python/generator.h"
#include "google/protobuf/compiler/python/pyi_generator.h"
#include "google/protobuf/compiler/retention.h"
#include "google/protobuf/compiler/ruby/rbs_generator.h"
#include "google/protobuf/compiler/ruby/ruby_generator.h"
#include "google/protobuf/compiler/rust/generator.h"
#include "google/protobuf/descriptor.h"
#include "google/protobuf/io/zero_copy_stream.h"
#include "protoc_rs.h"

namespace protoc_rs {
namespace {

using ::google::protobuf::FileDescriptor;
using ::google::protobuf::FileDescriptorProto;
using ::google::protobuf::compiler::CodeGenerator;
using ::google::protobuf::compiler::CodeGeneratorRequest;
using ::google::protobuf::compiler::CodeGeneratorResponse;
using ::google::protobuf::compiler::GeneratorContext;

constexpr uint64_t kAllFeatures = CodeGenerator::FEATURE_PROTO3_OPTIONAL |
                                  CodeGenerator::FEATURE_SUPPORTS_EDITIONS;

bool Write(absl::string_view text, google::protobuf::io::ZeroCopyOutputStream* output) {
  while (!text.empty()) {
    void* buffer;
    int size;
    if (!output->Next(&buffer, &size)) return false;
    const size_t count = std::min(text.size(), static_cast<size_t>(size));
    text.copy(static_cast<char*>(buffer), count);
    text.remove_prefix(count);
    output->BackUp(size - static_cast<int>(count));
  }
  return true;
}

// Runs the generator with the flag, such as `--cpp_out`.
bool Generate(absl::string_view flag,
              const std::vector<const FileDescriptor*>& files,
              const std::string& parameter, GeneratorContext* context,
              std::string* error) {
  CodeGeneratorRequest request;
  if (!parameter.empty()) request.set_parameter(parameter);
  FileCollection all;
  for (const FileDescriptor* file : files) {
    request.add_file_to_generate(file->name());
    all.Add(file);
    FileDescriptorProto* source = request.add_source_file_descriptors();
    file->CopyTo(source);
    file->CopySourceCodeInfoTo(source);
  }
  *request.mutable_proto_file() = all.files().file();
  for (FileDescriptorProto& proto : *request.mutable_proto_file()) {
    for (const FileDescriptor* file : files) {
      if (proto.name() == file->name()) {
        proto = google::protobuf::compiler::StripSourceRetentionOptions(*file, true);
      }
    }
  }
  std::string result;
  if (!protoc_rs_generate(ToBytes(flag),
                          ToBytes(request.SerializePartialAsString()),
                          SinkFor(&result))) {
    *error = result;
    return false;
  }
  CodeGeneratorResponse response;
  (void)response.ParsePartialFromString(result);
  for (const CodeGeneratorResponse::File& file : response.file()) {
    std::unique_ptr<google::protobuf::io::ZeroCopyOutputStream> output(
        file.insertion_point().empty()
            ? context->Open(file.name())
            : context->OpenForInsertWithGeneratedCodeInfo(
                  file.name(), file.insertion_point(),
                  file.generated_code_info()));
    if (!Write(file.content(), output.get())) {
      *error = "Cannot write " + file.name() + ".";
      return false;
    }
  }
  return true;
}

}  // namespace
}  // namespace protoc_rs

namespace google {
namespace protobuf {
namespace compiler {

namespace cpp {

bool CppGenerator::Generate(const FileDescriptor* file,
                            const std::string& parameter,
                            GeneratorContext* generator_context,
                            std::string* error) const {
  return GenerateAll({file}, parameter, generator_context, error);
}

bool CppGenerator::GenerateAll(const std::vector<const FileDescriptor*>& files,
                               const std::string& parameter,
                               GeneratorContext* generator_context,
                               std::string* error) const {
  if (!opensource_runtime_ || !runtime_include_base_.empty()) {
    *error = "protoc-rs only generates code for the open-source runtime.";
    return false;
  }
  return protoc_rs::Generate("--cpp_out", files, parameter, generator_context,
                             error);
}

}  // namespace cpp

namespace csharp {

Generator::Generator() = default;
Generator::~Generator() = default;

uint64_t Generator::GetSupportedFeatures() const {
  return protoc_rs::kAllFeatures;
}

bool Generator::Generate(const FileDescriptor* file,
                         const std::string& parameter,
                         GeneratorContext* generator_context,
                         std::string* error) const {
  return protoc_rs::Generate("--csharp_out", {file}, parameter,
                             generator_context, error);
}

}  // namespace csharp

namespace java {

JavaGenerator::JavaGenerator() = default;
JavaGenerator::~JavaGenerator() = default;

uint64_t JavaGenerator::GetSupportedFeatures() const {
  return protoc_rs::kAllFeatures;
}

bool JavaGenerator::Generate(const FileDescriptor* file,
                             const std::string& parameter,
                             GeneratorContext* context,
                             std::string* error) const {
  return protoc_rs::Generate("--java_out", {file}, parameter, context, error);
}

}  // namespace java

namespace kotlin {

KotlinGenerator::KotlinGenerator() = default;
KotlinGenerator::~KotlinGenerator() = default;

uint64_t KotlinGenerator::GetSupportedFeatures() const {
  return protoc_rs::kAllFeatures;
}

bool KotlinGenerator::Generate(const FileDescriptor* file,
                               const std::string& parameter,
                               GeneratorContext* context,
                               std::string* error) const {
  return protoc_rs::Generate("--kotlin_out", {file}, parameter, context, error);
}

}  // namespace kotlin

namespace objectivec {

bool ObjectiveCGenerator::Generate(const FileDescriptor* file,
                                   const std::string& parameter,
                                   GeneratorContext* context,
                                   std::string* error) const {
  return GenerateAll({file}, parameter, context, error);
}

bool ObjectiveCGenerator::GenerateAll(
    const std::vector<const FileDescriptor*>& files,
    const std::string& parameter, GeneratorContext* context,
    std::string* error) const {
  return protoc_rs::Generate("--objc_out", files, parameter, context, error);
}

}  // namespace objectivec

namespace php {

bool Generator::Generate(const FileDescriptor* file,
                         const std::string& parameter,
                         GeneratorContext* generator_context,
                         std::string* error) const {
  return GenerateAll({file}, parameter, generator_context, error);
}

bool Generator::GenerateAll(const std::vector<const FileDescriptor*>& files,
                            const std::string& parameter,
                            GeneratorContext* generator_context,
                            std::string* error) const {
  return protoc_rs::Generate("--php_out", files, parameter, generator_context,
                             error);
}

}  // namespace php

namespace python {

Generator::Generator() = default;
Generator::~Generator() = default;

bool Generator::Generate(const FileDescriptor* file,
                         const std::string& parameter,
                         GeneratorContext* generator_context,
                         std::string* error) const {
  return protoc_rs::Generate("--python_out", {file}, parameter,
                             generator_context, error);
}

PyiGenerator::PyiGenerator() = default;
PyiGenerator::~PyiGenerator() = default;

bool PyiGenerator::Generate(const FileDescriptor* file,
                            const std::string& parameter,
                            GeneratorContext* generator_context,
                            std::string* error) const {
  return protoc_rs::Generate("--pyi_out", {file}, parameter, generator_context,
                             error);
}

}  // namespace python

namespace ruby {

bool Generator::Generate(const FileDescriptor* file,
                         const std::string& parameter,
                         GeneratorContext* generator_context,
                         std::string* error) const {
  return protoc_rs::Generate("--ruby_out", {file}, parameter, generator_context,
                             error);
}

bool RBSGenerator::Generate(const FileDescriptor* file,
                            const std::string& parameter,
                            GeneratorContext* generator_context,
                            std::string* error) const {
  return protoc_rs::Generate("--rbs_out", {file}, parameter, generator_context,
                             error);
}

}  // namespace ruby

namespace rust {

bool RustGenerator::Generate(const FileDescriptor* file,
                             const std::string& parameter,
                             GeneratorContext* generator_context,
                             std::string* error) const {
  // The code of a file depends on the other files of the crate. The library
  // gets them all at once, so the call for the first one writes all code.
  std::vector<const FileDescriptor*> crate;
  generator_context->ListParsedFiles(&crate);
  if (crate.empty()) crate.push_back(file);
  if (crate.front() != file) return true;
  return protoc_rs::Generate("--rust_out", crate, parameter, generator_context,
                             error);
}

}  // namespace rust

}  // namespace compiler
}  // namespace protobuf
}  // namespace google
