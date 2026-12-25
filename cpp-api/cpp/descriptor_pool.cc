// `DescriptorPool::BuildFile`: the library checks a file, and the official
// code, whose symbols have the prefix `protoc_rs_official_`, makes the
// descriptor objects.

#include <algorithm>
#include <string>
#include <vector>

#include "absl/base/const_init.h"
#include "absl/base/no_destructor.h"
#include "absl/container/flat_hash_map.h"
#include "absl/log/absl_log.h"
#include "absl/strings/str_cat.h"
#include "absl/strings/string_view.h"
#include "absl/synchronization/mutex.h"
#include "convert.h"
#include "google/protobuf/descriptor.h"
#include "google/protobuf/descriptor.pb.h"
#include "google/protobuf/reflection.h"
#include "protoc_rs.h"

using ::google::protobuf::DescriptorDatabase;
using ::google::protobuf::DescriptorPool;
using ::google::protobuf::ExtDeclEnforcementLevel;
using ::google::protobuf::FeatureSetDefaults;
using ::google::protobuf::FieldDescriptor;
using ::google::protobuf::FileDescriptor;
using ::google::protobuf::FileDescriptorProto;
using ::google::protobuf::Message;

extern "C" {
const FileDescriptor* protoc_rs_official_build_file(
    DescriptorPool* pool, const FileDescriptorProto& proto);
const FileDescriptor* protoc_rs_official_build_file_collecting_errors(
    DescriptorPool* pool, const FileDescriptorProto& proto,
    DescriptorPool::ErrorCollector* error_collector);
}

namespace protoc_rs {
using DirectInputs = absl::flat_hash_map<std::string, bool>;

PROTOC_RS_ACCESS(PoolDatabase, DescriptorDatabase* DescriptorPool::*,
                 DescriptorPool::fallback_database_)
PROTOC_RS_ACCESS(PoolDependencies, bool DescriptorPool::*,
                 DescriptorPool::enforce_dependencies_)
PROTOC_RS_ACCESS(PoolUnknown, bool DescriptorPool::*,
                 DescriptorPool::allow_unknown_)
PROTOC_RS_ACCESS(PoolWeak, bool DescriptorPool::*, DescriptorPool::enforce_weak_)
PROTOC_RS_ACCESS(PoolDeclarations, ExtDeclEnforcementLevel DescriptorPool::*,
                 DescriptorPool::enforce_extension_declarations_)
PROTOC_RS_ACCESS(PoolUtf8, bool DescriptorPool::*,
                 DescriptorPool::disallow_enforce_utf8_)
PROTOC_RS_ACCESS(PoolNaming, bool DescriptorPool::*,
                 DescriptorPool::enforce_naming_style_)
PROTOC_RS_ACCESS(PoolLimits, bool DescriptorPool::*,
                 DescriptorPool::enforce_proto_limits_)
PROTOC_RS_ACCESS(PoolSupport, bool DescriptorPool::*,
                 DescriptorPool::enforce_feature_support_validation_)
PROTOC_RS_ACCESS(PoolVisibility, bool DescriptorPool::*,
                 DescriptorPool::enforce_symbol_visibility_)
PROTOC_RS_ACCESS(PoolInputs, DirectInputs DescriptorPool::*,
                 DescriptorPool::direct_input_files_)
PROTOC_RS_ACCESS(PoolDefaults,
                 const FeatureSetDefaults& (DescriptorPool::*)() const,
                 DescriptorPool::GetFeatureSetDefaults)

namespace {

// Names of the files that were built in a pool. A pool at the same address as
// an older one inherits its names, so they are only hints.
class BuiltFiles {
 public:
  void Add(const DescriptorPool* pool, absl::string_view name) {
    absl::MutexLock lock(mutex_);
    std::vector<std::string>& names = names_[pool];
    if (std::find(names.begin(), names.end(), name) == names.end()) {
      names.emplace_back(name);
    }
  }

  std::vector<std::string> NamesIn(const DescriptorPool* pool) {
    absl::MutexLock lock(mutex_);
    return names_[pool];
  }

 private:
  absl::Mutex mutex_;
  absl::flat_hash_map<const DescriptorPool*, std::vector<std::string>> names_;
};

BuiltFiles& GetBuiltFiles() {
  static absl::NoDestructor<BuiltFiles> files;
  return *files;
}

// Keeps the first error of the official code.
class FirstError : public DescriptorPool::ErrorCollector {
 public:
  void RecordError(absl::string_view filename, absl::string_view element_name,
                   const Message* descriptor, ErrorLocation location,
                   absl::string_view message) override {
    if (text_.empty()) text_ = absl::StrCat(element_name, ": ", message);
  }

  const std::string& text() const { return text_; }

 private:
  std::string text_;
};

// Whether the pool already has this very file.
bool HasSameFile(const DescriptorPool& pool, const FileDescriptorProto& proto) {
  const FileDescriptor* file = pool.FindFileByName(proto.name());
  if (file == nullptr || file->pool() != &pool) return false;
  FileDescriptorProto existing;
  file->CopyTo(&existing);
  if (proto.syntax() == "proto2") existing.set_syntax("proto2");
  return existing.SerializePartialAsString() ==
         proto.SerializePartialAsString();
}

const FileDescriptor* BuildFile(DescriptorPool* pool,
                                const FileDescriptorProto& proto,
                                DescriptorPool::ErrorCollector* collector) {
  const PoolSettings settings(*pool);
  const bool has_weak_import =
      proto.weak_dependency_size() > 0 && !(pool->*Get(PoolWeak()));
  if (!settings.is_supported() || has_weak_import || HasSameFile(*pool, proto)) {
    protoc_rs_count_official_pool();
    const FileDescriptor* file =
        collector == nullptr
            ? protoc_rs_official_build_file(pool, proto)
            : protoc_rs_official_build_file_collecting_errors(pool, proto,
                                                              collector);
    if (file != nullptr) GetBuiltFiles().Add(pool, proto.name());
    return file;
  }

  bool is_first_error = true;
  auto report = [&](const ProtocRsElementMessage& message) {
    const absl::string_view element = ToView(message.element);
    const absl::string_view text = ToView(message.text);
    if (collector == nullptr) {
      if (message.is_warning) return;
      if (is_first_error) {
        ABSL_LOG(ERROR) << "Invalid proto descriptor for file \""
                        << ToView(message.file) << "\":";
      }
      is_first_error = false;
      ABSL_LOG(ERROR) << "  " << element << ": " << text;
      return;
    }
    const Message* descriptor =
        FindByPath(proto, {message.path, message.path_size});
    const auto location =
        static_cast<DescriptorPool::ErrorCollector::ErrorLocation>(
            message.location);
    if (message.is_warning) {
      collector->RecordWarning(ToView(message.file), element, descriptor,
                               location, text);
    } else {
      collector->RecordError(ToView(message.file), element, descriptor,
                             location, text);
    }
  };
  FileCollection files;
  AddBuiltFiles(pool, &files);
  for (const std::string& name : proto.dependency()) {
    files.Add(pool->FindFileByName(name));
  }
  for (const std::string& name : proto.option_dependency()) {
    files.Add(pool->FindFileByName(name));
  }
  if (!protoc_rs_pool_check_file(ToBytes(files.Serialize()),
                                 ToBytes(proto.SerializePartialAsString()),
                                 settings.get(), ElementReporterFor(report))) {
    return nullptr;
  }

  FirstError first_error;
  const FileDescriptor* file =
      protoc_rs_official_build_file_collecting_errors(pool, proto,
                                                      &first_error);
  if (file == nullptr) {
    const std::string text = absl::StrCat(
        "protoc-rs accepts this file, but the official code does not: ",
        first_error.text());
    if (collector == nullptr) {
      ABSL_LOG(ERROR) << text;
    } else {
      collector->RecordError(proto.name(), proto.name(), &proto,
                             DescriptorPool::ErrorCollector::OTHER, text);
    }
    return nullptr;
  }
  GetBuiltFiles().Add(pool, proto.name());
  return file;
}

}  // namespace

const Message* FindByPath(const Message& root, absl::Span<const int32_t> path) {
  const Message* message = &root;
  while (!path.empty()) {
    const FieldDescriptor* field =
        message->GetDescriptor()->FindFieldByNumber(path.front());
    path.remove_prefix(1);
    if (field == nullptr ||
        field->cpp_type() != FieldDescriptor::CPPTYPE_MESSAGE) {
      break;
    }
    const google::protobuf::Reflection* reflection = message->GetReflection();
    if (!field->is_repeated()) {
      message = &reflection->GetMessage(*message, field);
      continue;
    }
    if (path.empty() || path.front() < 0 ||
        path.front() >= reflection->FieldSize(*message, field)) {
      break;
    }
    message = &reflection->GetRepeatedMessage(*message, field, path.front());
    path.remove_prefix(1);
  }
  return message;
}

void FileCollection::Add(const FileDescriptor* file) {
  if (file == nullptr || file->is_placeholder() || !seen_.insert(file).second) {
    return;
  }
  for (int i = 0; i < file->dependency_count(); ++i) Add(file->dependency(i));
  for (int i = 0; i < file->option_dependency_count(); ++i) {
    Add(file->pool()->FindFileByName(file->option_dependency_name(i)));
  }
  file->CopyTo(files_.add_file());
}

void AddBuiltFiles(const DescriptorPool* pool, FileCollection* files) {
  for (const std::string& name : GetBuiltFiles().NamesIn(pool)) {
    files->Add(pool->FindFileByName(name));
  }
}

PoolSettings::PoolSettings(const DescriptorPool& pool)
    : feature_defaults_(
          (pool.*Get(PoolDefaults()))().SerializePartialAsString()),
      settings_() {
  for (const auto& [name, is_error] : pool.*Get(PoolInputs())) {
    direct_inputs_.push_back({ToBytes(name), is_error});
  }
  settings_.feature_defaults = ToBytes(feature_defaults_);
  settings_.direct_inputs = direct_inputs_.data();
  settings_.direct_input_count = direct_inputs_.size();
  settings_.extension_declarations =
      static_cast<uint8_t>(pool.*Get(PoolDeclarations()));
  settings_.enforce_naming_style = pool.*Get(PoolNaming());
  settings_.enforce_limits = pool.*Get(PoolLimits());
  settings_.enforce_visibility = pool.*Get(PoolVisibility());
  settings_.check_feature_support = pool.*Get(PoolSupport());
  is_supported_ = pool.*Get(PoolDependencies()) &&
                  !(pool.*Get(PoolUnknown())) && !(pool.*Get(PoolUtf8()));
}

}  // namespace protoc_rs

namespace google {
namespace protobuf {

const FileDescriptor* DescriptorPool::BuildFile(
    const FileDescriptorProto& proto) {
  return BuildFileCollectingErrors(proto, nullptr);
}

const FileDescriptor* DescriptorPool::BuildFileCollectingErrors(
    const FileDescriptorProto& proto, ErrorCollector* error_collector) {
  // The official code refuses to build files in a pool with a database.
  if (this->*Get(protoc_rs::PoolDatabase()) != nullptr) {
    return protoc_rs_official_build_file(this, proto);
  }
  return protoc_rs::BuildFile(this, proto, error_collector);
}

}  // namespace protobuf
}  // namespace google
