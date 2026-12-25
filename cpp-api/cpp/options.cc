// `compiler::StripSourceRetentionOptions` and `FeatureResolver`.

#include <string>
#include <utility>
#include <vector>

#include "absl/status/status.h"
#include "absl/status/statusor.h"
#include "absl/strings/string_view.h"
#include "absl/types/span.h"
#include "convert.h"
#include "google/protobuf/compiler/retention.h"
#include "google/protobuf/descriptor.h"
#include "google/protobuf/descriptor.pb.h"
#include "google/protobuf/feature_resolver.h"
#include "google/protobuf/message.h"
#include "protoc_rs.h"

namespace protoc_rs {
namespace {

using ::google::protobuf::Descriptor;
using ::google::protobuf::DescriptorPool;
using ::google::protobuf::DescriptorProto;
using ::google::protobuf::EnumDescriptor;
using ::google::protobuf::EnumDescriptorProto;
using ::google::protobuf::EnumValueDescriptor;
using ::google::protobuf::FieldDescriptor;
using ::google::protobuf::FileDescriptor;
using ::google::protobuf::FileDescriptorProto;
using ::google::protobuf::Message;
using ::google::protobuf::MethodDescriptor;
using ::google::protobuf::OneofDescriptor;
using ::google::protobuf::Reflection;
using ::google::protobuf::ServiceDescriptor;
using ::google::protobuf::ServiceDescriptorProto;

using Path = std::vector<int32_t>;

Path Child(Path path, int number, int index) {
  path.push_back(number);
  path.push_back(index);
  return path;
}

// Paths in `FileDescriptorProto`.

Path PathOf(const Descriptor& message) {
  const Descriptor* parent = message.containing_type();
  return parent == nullptr
             ? Child({}, FileDescriptorProto::kMessageTypeFieldNumber,
                     message.index())
             : Child(PathOf(*parent), DescriptorProto::kNestedTypeFieldNumber,
                     message.index());
}

Path PathOf(const FieldDescriptor& field) {
  if (!field.is_extension()) {
    return Child(PathOf(*field.containing_type()),
                 DescriptorProto::kFieldFieldNumber, field.index());
  }
  const Descriptor* scope = field.extension_scope();
  return scope == nullptr
             ? Child({}, FileDescriptorProto::kExtensionFieldNumber,
                     field.index())
             : Child(PathOf(*scope), DescriptorProto::kExtensionFieldNumber,
                     field.index());
}

Path PathOf(const OneofDescriptor& oneof) {
  return Child(PathOf(*oneof.containing_type()),
               DescriptorProto::kOneofDeclFieldNumber, oneof.index());
}

Path PathOf(const EnumDescriptor& item) {
  const Descriptor* parent = item.containing_type();
  return parent == nullptr
             ? Child({}, FileDescriptorProto::kEnumTypeFieldNumber, item.index())
             : Child(PathOf(*parent), DescriptorProto::kEnumTypeFieldNumber,
                     item.index());
}

Path PathOf(const EnumValueDescriptor& value) {
  return Child(PathOf(*value.type()), EnumDescriptorProto::kValueFieldNumber,
               value.index());
}

Path PathOf(const ServiceDescriptor& service) {
  return Child({}, FileDescriptorProto::kServiceFieldNumber, service.index());
}

Path PathOf(const MethodDescriptor& method) {
  return Child(PathOf(*method.service()),
               ServiceDescriptorProto::kMethodFieldNumber, method.index());
}

Path PathOf(const Descriptor& message, const Descriptor::ExtensionRange& range) {
  return Child(PathOf(message), DescriptorProto::kExtensionRangeFieldNumber,
               range.index());
}

// The part of the stripped file that the path leads to.
template <typename Proto>
Proto StrippedPart(const FileDescriptor& file, const Path& path) {
  const FileDescriptorProto stripped =
      google::protobuf::compiler::StripSourceRetentionOptions(file, false);
  return static_cast<const Proto&>(*FindByPath(stripped, path));
}

template <typename Proto>
auto StrippedOptions(const FileDescriptor& file, const Path& path) {
  return StrippedPart<Proto>(file, path).options();
}

absl::Status Error(absl::string_view message) {
  return absl::FailedPreconditionError(message);
}

// Reads the result of a call that returned `is_ok`.
template <typename Proto>
absl::StatusOr<Proto> ToStatusOr(bool is_ok, const std::string& result) {
  if (!is_ok) return Error(result);
  Proto proto;
  if (!proto.ParsePartialFromString(result)) return Error("Invalid result.");
  return proto;
}

// Adds the files of all extensions that are set in the message or below.
void AddExtensionFiles(const Message& message, FileCollection* files) {
  const Reflection* reflection = message.GetReflection();
  std::vector<const FieldDescriptor*> fields;
  reflection->ListFields(message, &fields);
  for (const FieldDescriptor* field : fields) {
    if (field->is_extension()) files->Add(field->file());
    if (field->cpp_type() != FieldDescriptor::CPPTYPE_MESSAGE) continue;
    if (!field->is_repeated()) {
      AddExtensionFiles(reflection->GetMessage(message, field), files);
      continue;
    }
    for (int i = 0; i < reflection->FieldSize(message, field); ++i) {
      AddExtensionFiles(reflection->GetRepeatedMessage(message, field, i),
                        files);
    }
  }
}

}  // namespace
}  // namespace protoc_rs

namespace google {
namespace protobuf {
namespace compiler {

using ::protoc_rs::PathOf;
using ::protoc_rs::StrippedOptions;
using ::protoc_rs::StrippedPart;

FileDescriptorProto StripSourceRetentionOptions(const FileDescriptor& file,
                                                bool include_source_code_info) {
  FileDescriptorProto proto;
  file.CopyTo(&proto);
  if (include_source_code_info) file.CopySourceCodeInfoTo(&proto);
  protoc_rs::FileCollection files;
  files.Add(&file);
  std::string stripped;
  protoc_rs_strip_options(protoc_rs::ToBytes(files.Serialize()),
                          protoc_rs::ToBytes(proto.SerializePartialAsString()),
                          protoc_rs::SinkFor(&stripped));
  (void)proto.ParsePartialFromString(stripped);
  return proto;
}

void StripSourceRetentionOptions(const DescriptorPool& pool,
                                 FileDescriptorProto& file_proto) {
  protoc_rs::FileCollection files;
  files.Add(pool.FindFileByName(file_proto.name()));
  for (const std::string& name : file_proto.dependency()) {
    files.Add(pool.FindFileByName(name));
  }
  for (const std::string& name : file_proto.option_dependency()) {
    files.Add(pool.FindFileByName(name));
  }
  std::string stripped;
  protoc_rs_strip_options(
      protoc_rs::ToBytes(files.Serialize()),
      protoc_rs::ToBytes(file_proto.SerializePartialAsString()),
      protoc_rs::SinkFor(&stripped));
  (void)file_proto.ParsePartialFromString(stripped);
}

DescriptorProto StripSourceRetentionOptions(const Descriptor& message) {
  return StrippedPart<DescriptorProto>(*message.file(), PathOf(message));
}

DescriptorProto::ExtensionRange StripSourceRetentionOptions(
    const Descriptor& message, const Descriptor::ExtensionRange& range) {
  return StrippedPart<DescriptorProto::ExtensionRange>(*message.file(),
                                                       PathOf(message, range));
}

EnumDescriptorProto StripSourceRetentionOptions(const EnumDescriptor& enm) {
  return StrippedPart<EnumDescriptorProto>(*enm.file(), PathOf(enm));
}

FieldDescriptorProto StripSourceRetentionOptions(const FieldDescriptor& field) {
  return StrippedPart<FieldDescriptorProto>(*field.file(), PathOf(field));
}

OneofDescriptorProto StripSourceRetentionOptions(const OneofDescriptor& oneof) {
  return StrippedPart<OneofDescriptorProto>(*oneof.file(), PathOf(oneof));
}

EnumOptions StripLocalSourceRetentionOptions(const EnumDescriptor& descriptor) {
  return StrippedOptions<EnumDescriptorProto>(*descriptor.file(),
                                              PathOf(descriptor));
}

EnumValueOptions StripLocalSourceRetentionOptions(
    const EnumValueDescriptor& descriptor) {
  return StrippedOptions<EnumValueDescriptorProto>(*descriptor.type()->file(),
                                                   PathOf(descriptor));
}

FieldOptions StripLocalSourceRetentionOptions(
    const FieldDescriptor& descriptor) {
  return StrippedOptions<FieldDescriptorProto>(*descriptor.file(),
                                               PathOf(descriptor));
}

FileOptions StripLocalSourceRetentionOptions(const FileDescriptor& descriptor) {
  return StrippedOptions<FileDescriptorProto>(descriptor, {});
}

MessageOptions StripLocalSourceRetentionOptions(const Descriptor& descriptor) {
  return StrippedOptions<DescriptorProto>(*descriptor.file(),
                                          PathOf(descriptor));
}

ExtensionRangeOptions StripLocalSourceRetentionOptions(
    const Descriptor& descriptor, const Descriptor::ExtensionRange& range) {
  return StrippedOptions<DescriptorProto::ExtensionRange>(
      *descriptor.file(), PathOf(descriptor, range));
}

MethodOptions StripLocalSourceRetentionOptions(
    const MethodDescriptor& descriptor) {
  return StrippedOptions<MethodDescriptorProto>(*descriptor.service()->file(),
                                                PathOf(descriptor));
}

OneofOptions StripLocalSourceRetentionOptions(
    const OneofDescriptor& descriptor) {
  return StrippedOptions<OneofDescriptorProto>(*descriptor.file(),
                                               PathOf(descriptor));
}

ServiceOptions StripLocalSourceRetentionOptions(
    const ServiceDescriptor& descriptor) {
  return StrippedOptions<ServiceDescriptorProto>(*descriptor.file(),
                                                 PathOf(descriptor));
}

}  // namespace compiler

absl::StatusOr<FeatureSetDefaults> FeatureResolver::CompileDefaults(
    const Descriptor* feature_set,
    absl::Span<const FieldDescriptor* const> extensions,
    Edition minimum_edition, Edition maximum_edition) {
  protoc_rs::FileCollection files;
  if (feature_set != nullptr) files.Add(feature_set->file());
  std::vector<ProtocRsBytes> names;
  for (const FieldDescriptor* extension : extensions) {
    if (extension == nullptr) {
      names.push_back(protoc_rs::ToBytes(""));
      continue;
    }
    if (feature_set != nullptr) files.Add(extension->file());
    names.push_back(protoc_rs::ToBytes(extension->full_name()));
  }
  std::string result;
  const bool is_ok = protoc_rs_compile_feature_defaults(
      protoc_rs::ToBytes(files.Serialize()), names.data(), names.size(),
      minimum_edition, maximum_edition, protoc_rs::SinkFor(&result));
  return protoc_rs::ToStatusOr<FeatureSetDefaults>(is_ok, result);
}

absl::StatusOr<FeatureResolver> FeatureResolver::Create(
    Edition edition, const FeatureSetDefaults& defaults) {
  std::string result;
  const bool is_ok = protoc_rs_resolver_features(
      protoc_rs::ToBytes(defaults.SerializePartialAsString()), edition,
      protoc_rs::SinkFor(&result));
  absl::StatusOr<FeatureSet> features =
      protoc_rs::ToStatusOr<FeatureSet>(is_ok, result);
  if (!features.ok()) return features.status();
  return FeatureResolver(std::move(features).value());
}

absl::StatusOr<FeatureSet> internal::GetEditionFeatureSetDefaults(
    Edition edition, const FeatureSetDefaults& defaults) {
  std::string result;
  const bool is_ok = protoc_rs_edition_features(
      protoc_rs::ToBytes(defaults.SerializePartialAsString()), edition,
      protoc_rs::SinkFor(&result));
  return protoc_rs::ToStatusOr<FeatureSet>(is_ok, result);
}

absl::StatusOr<FeatureSet> FeatureResolver::MergeFeatures(
    const FeatureSet& merged_parent, const FeatureSet& unmerged_child) const {
  FeatureSet parent = defaults_;
  parent.MergeFrom(merged_parent);
  std::string result;
  const bool is_ok = protoc_rs_merge_features(
      protoc_rs::ToBytes(parent.SerializePartialAsString()),
      protoc_rs::ToBytes(unmerged_child.SerializePartialAsString()),
      protoc_rs::SinkFor(&result));
  return protoc_rs::ToStatusOr<FeatureSet>(is_ok, result);
}

FeatureResolver::ValidationResults FeatureResolver::ValidateFeatureLifetimes(
    Edition edition, const Message& option, const Descriptor* pool_descriptor) {
  protoc_rs::FileCollection files;
  if (pool_descriptor != nullptr) {
    const DescriptorPool* pool = pool_descriptor->file()->pool();
    files.Add(pool_descriptor->file());
    protoc_rs::AddBuiltFiles(pool, &files);
    std::vector<const FieldDescriptor*> extensions;
    pool->FindAllExtensions(pool_descriptor, &extensions);
    for (const FieldDescriptor* extension : extensions) {
      files.Add(extension->file());
    }
  } else {
    files.Add(option.GetDescriptor()->file());
    protoc_rs::AddExtensionFiles(option, &files);
  }
  ValidationResults results;
  auto report = [&](const ProtocRsSourceMessage& message) {
    auto& texts = message.is_warning ? results.warnings : results.errors;
    texts.emplace_back(protoc_rs::ToView(message.text));
  };
  protoc_rs_check_lifetimes(
      protoc_rs::ToBytes(files.Serialize()),
      protoc_rs::ToBytes(option.GetDescriptor()->full_name()),
      protoc_rs::ToBytes(option.SerializePartialAsString()), edition,
      protoc_rs::SourceReporterFor(report));
  return results;
}

absl::Status FeatureResolver::ValidateFeatureSupport(
    const FieldOptions::FeatureSupport& support, absl::string_view full_name) {
  std::string error;
  const bool is_ok = protoc_rs_check_feature_support(
      protoc_rs::ToBytes(support.SerializePartialAsString()),
      protoc_rs::ToBytes(full_name), protoc_rs::SinkFor(&error));
  return is_ok ? absl::OkStatus() : protoc_rs::Error(error);
}

absl::Status FeatureResolver::ValidateFieldFeatureSupport(
    const FieldDescriptor& field) {
  protoc_rs::FileCollection files;
  files.Add(field.file());
  std::string error;
  const bool is_ok = protoc_rs_check_field_support(
      protoc_rs::ToBytes(files.Serialize()),
      protoc_rs::ToBytes(field.full_name()), protoc_rs::SinkFor(&error));
  return is_ok ? absl::OkStatus() : protoc_rs::Error(error);
}

}  // namespace protobuf
}  // namespace google
