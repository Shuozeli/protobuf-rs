// `compiler::CommandLineInterface`.

#include <string>
#include <vector>

#include "absl/strings/str_cat.h"
#include "convert.h"
#include "google/protobuf/compiler/code_generator.h"
#include "google/protobuf/compiler/command_line_interface.h"
#include "google/protobuf/compiler/plugin.h"
#include "google/protobuf/compiler/plugin.pb.h"
#include "google/protobuf/descriptor.h"
#include "google/protobuf/descriptor.pb.h"
#include "protoc_rs.h"

namespace protoc_rs {
namespace {

using ::google::protobuf::FeatureSet;
using ::google::protobuf::FieldDescriptor;
using ::google::protobuf::compiler::CodeGenerator;
using ::google::protobuf::compiler::CodeGeneratorRequest;
using ::google::protobuf::compiler::CodeGeneratorResponse;

bool Generate(void* context, ProtocRsBytes request_bytes, ProtocRsSink result) {
  CodeGeneratorRequest request;
  CodeGeneratorResponse response;
  std::string error;
  std::string bytes;
  const auto* generator = static_cast<const CodeGenerator*>(context);
  bool is_ok = request.ParsePartialFromArray(
      request_bytes.data, static_cast<int>(request_bytes.size));
  is_ok = is_ok && google::protobuf::compiler::GenerateCode(request, *generator,
                                                  &response, &error);
  bytes = is_ok ? response.SerializePartialAsString() : error;
  result.write(result.context, ToBytes(bytes));
  return is_ok;
}

}  // namespace
}  // namespace protoc_rs

namespace google {
namespace protobuf {
namespace compiler {

const char* const CommandLineInterface::kPathSeparator = ":";

CommandLineInterface::CommandLineInterface() = default;

CommandLineInterface::~CommandLineInterface() = default;

void CommandLineInterface::RegisterGenerator(const std::string& flag_name,
                                             CodeGenerator* generator,
                                             const std::string& help_text) {
  RegisterGenerator(flag_name, "", generator, help_text);
}

void CommandLineInterface::RegisterGenerator(
    const std::string& flag_name, const std::string& option_flag_name,
    CodeGenerator* generator, const std::string& help_text) {
  GeneratorInfo info;
  info.flag_name = flag_name;
  info.option_flag_name = option_flag_name;
  info.generator = generator;
  info.help_text = help_text;
  generators_by_flag_name_[flag_name] = info;
}

void CommandLineInterface::AllowPlugins(const std::string& exe_name_prefix) {
  plugin_prefix_ = exe_name_prefix;
}

int CommandLineInterface::Run(int argc, const char* const argv[]) {
  ProtocRsProgram* program = protoc_rs_program_new();
  for (const auto& [flag, info] : generators_by_flag_name_) {
    protoc_rs::FileCollection files;
    files.Add(FeatureSet::descriptor()->file());
    std::vector<ProtocRsBytes> names;
    const std::vector<const FieldDescriptor*> features =
        info.generator->GetFeatureExtensions();
    for (const FieldDescriptor* feature : features) {
      if (feature == nullptr) {
        names.push_back(protoc_rs::ToBytes(""));
        continue;
      }
      files.Add(feature->file());
      names.push_back(protoc_rs::ToBytes(feature->full_name()));
    }
    const std::string file_bytes = files.Serialize();
    ProtocRsGenerator generator;
    generator.flag = protoc_rs::ToBytes(info.flag_name);
    generator.option_flag = protoc_rs::ToBytes(info.option_flag_name);
    generator.help = protoc_rs::ToBytes(info.help_text);
    generator.supported_features = info.generator->GetSupportedFeatures();
    generator.minimum_edition = info.generator->GetMinimumEdition();
    generator.maximum_edition = info.generator->GetMaximumEdition();
    generator.feature_files = protoc_rs::ToBytes(file_bytes);
    generator.feature_names = names.data();
    generator.feature_count = names.size();
    generator.context = info.generator;
    generator.generate = protoc_rs::Generate;
    protoc_rs_program_add_generator(program, generator);
  }
  if (!plugin_prefix_.empty()) {
    protoc_rs_program_allow_plugins(program,
                                    protoc_rs::ToBytes(plugin_prefix_));
  }
  protoc_rs_program_set_version_info(program,
                                     protoc_rs::ToBytes(version_info_));
  std::vector<ProtocRsBytes> arguments;
  for (int i = 0; i < argc; ++i) {
    arguments.push_back(protoc_rs::ToBytes(argv[i]));
  }
  const int exit_code =
      protoc_rs_program_run(program, arguments.data(), arguments.size());
  protoc_rs_program_free(program);
  return exit_code;
}

}  // namespace compiler
}  // namespace protobuf
}  // namespace google
