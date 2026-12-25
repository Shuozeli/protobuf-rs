// `compiler::Importer` and the classes it works with.
//
// An `Importer` compiles a file with the library. Then its official
// `DescriptorPool` loads the same file to make the descriptor objects.

#include <fcntl.h>

#include <cerrno>
#include <memory>
#include <string>
#include <utility>
#include <vector>

#include "absl/base/no_destructor.h"
#include "absl/container/flat_hash_map.h"
#include "absl/strings/str_cat.h"
#include "absl/strings/string_view.h"
#include "absl/synchronization/mutex.h"
#include "convert.h"
#include "google/protobuf/compiler/importer.h"
#include "google/protobuf/compiler/parser.h"
#include "google/protobuf/io/tokenizer.h"
#include "google/protobuf/io/zero_copy_stream.h"
#include "google/protobuf/io/zero_copy_stream_impl.h"
#include "google/protobuf/text_format.h"
#include "protoc_rs.h"

namespace protoc_rs {
using ::google::protobuf::DescriptorProto;
using ::google::protobuf::ExtensionRangeOptions;
using ::google::protobuf::FileDescriptorProto;
using ::google::protobuf::compiler::Importer;
using ::google::protobuf::compiler::MultiFileErrorCollector;
using ::google::protobuf::compiler::SourceTree;
using ::google::protobuf::compiler::SourceTreeDescriptorDatabase;

// By file, the messages and the files with the declarations of their
// extensions.
using DeclarationFiles =
    absl::flat_hash_map<std::string,
                        std::vector<std::pair<std::string, std::string>>>;

PROTOC_RS_ACCESS(DatabaseTree, SourceTree* SourceTreeDescriptorDatabase::*,
                 SourceTreeDescriptorDatabase::source_tree_)
PROTOC_RS_ACCESS(DatabaseErrors,
                 MultiFileErrorCollector* SourceTreeDescriptorDatabase::*,
                 SourceTreeDescriptorDatabase::error_collector_)
PROTOC_RS_ACCESS(DatabaseDeclarations,
                 DeclarationFiles SourceTreeDescriptorDatabase::*,
                 SourceTreeDescriptorDatabase::declarations_files_)

namespace {

// The library's side of all importers. The header has no member for it.
class Importers {
 public:
  void Add(const Importer* importer) {
    absl::MutexLock lock(mutex_);
    importers_[importer] = protoc_rs_importer_new();
  }

  void Remove(const Importer* importer) {
    absl::MutexLock lock(mutex_);
    protoc_rs_importer_free(importers_[importer]);
    importers_.erase(importer);
  }

  ProtocRsImporter* Find(const Importer* importer) {
    absl::MutexLock lock(mutex_);
    return importers_[importer];
  }

 private:
  absl::Mutex mutex_;
  absl::flat_hash_map<const Importer*, ProtocRsImporter*> importers_;
};

Importers& GetImporters() {
  static absl::NoDestructor<Importers> importers;
  return *importers;
}

bool ReadFile(void* context, ProtocRsBytes name, ProtocRsSink result) {
  auto* tree = static_cast<SourceTree*>(context);
  std::unique_ptr<google::protobuf::io::ZeroCopyInputStream> stream(
      tree->Open(ToView(name)));
  std::string content;
  if (stream == nullptr) {
    content = tree->GetLastErrorMessage();
  } else {
    const void* chunk;
    int size;
    while (stream->Next(&chunk, &size)) {
      content.append(static_cast<const char*>(chunk), size);
    }
  }
  result.write(result.context, ToBytes(content));
  return stream != nullptr;
}

template <typename Mapping>
std::vector<ProtocRsMapping> ToMappings(const std::vector<Mapping>& mappings) {
  std::vector<ProtocRsMapping> result;
  for (const Mapping& mapping : mappings) {
    result.push_back({ToBytes(mapping.virtual_path), ToBytes(mapping.disk_path)});
  }
  return result;
}

}  // namespace
}  // namespace protoc_rs

namespace google {
namespace protobuf {
namespace compiler {

class SourceTreeDescriptorDatabase::SingleFileErrorCollector
    : public io::ErrorCollector {
 public:
  SingleFileErrorCollector(absl::string_view filename,
                           MultiFileErrorCollector* collector)
      : filename_(filename), collector_(collector) {}

  bool had_errors() const { return had_errors_; }

  void RecordError(int line, int column, absl::string_view message) override {
    if (collector_ != nullptr) {
      collector_->RecordError(filename_, line, column, message);
    }
    had_errors_ = true;
  }

  void RecordWarning(int line, int column, absl::string_view message) override {
    if (collector_ != nullptr) {
      collector_->RecordWarning(filename_, line, column, message);
    }
  }

 private:
  std::string filename_;
  MultiFileErrorCollector* collector_;
  bool had_errors_ = false;
};

SourceTreeDescriptorDatabase::SourceTreeDescriptorDatabase(
    SourceTree* source_tree)
    : SourceTreeDescriptorDatabase(source_tree, nullptr) {}

SourceTreeDescriptorDatabase::SourceTreeDescriptorDatabase(
    SourceTree* source_tree, DescriptorDatabase* fallback_database)
    : source_tree_(source_tree),
      fallback_database_(fallback_database),
      error_collector_(nullptr),
      using_validation_error_collector_(false),
      validation_error_collector_(this) {}

SourceTreeDescriptorDatabase::~SourceTreeDescriptorDatabase() = default;

bool SourceTreeDescriptorDatabase::FindFileByName(absl::string_view filename,
                                                  FileDescriptorProto* output) {
  std::unique_ptr<io::ZeroCopyInputStream> input(source_tree_->Open(filename));
  if (input == nullptr) {
    if (fallback_database_ != nullptr &&
        fallback_database_->FindFileByName(filename, output)) {
      return ReadExtensionDeclarations(filename, output);
    }
    if (error_collector_ != nullptr) {
      error_collector_->RecordError(filename, -1, 0,
                                    source_tree_->GetLastErrorMessage());
    }
    return false;
  }
  SingleFileErrorCollector file_errors(filename, error_collector_);
  io::Tokenizer tokenizer(input.get(), &file_errors);
  Parser parser;
  parser.RecordErrorsTo(&file_errors);
  if (using_validation_error_collector_) {
    parser.RecordSourceLocationsTo(&source_locations_);
  }
  output->set_name(filename);
  return parser.Parse(&tokenizer, output) && !file_errors.had_errors() &&
         ReadExtensionDeclarations(filename, output);
}

bool SourceTreeDescriptorDatabase::FindFileContainingSymbol(
    absl::string_view symbol_name, FileDescriptorProto* output) {
  return false;
}

bool SourceTreeDescriptorDatabase::FindFileContainingExtension(
    absl::string_view containing_type, int field_number,
    FileDescriptorProto* output) {
  return false;
}

// `protoc` has no option for this, so the library does not know it.
bool SourceTreeDescriptorDatabase::ReadExtensionDeclarations(
    absl::string_view filename, FileDescriptorProto* output) const {
  const auto files = declarations_files_.find(filename);
  if (files == declarations_files_.end()) return true;
  for (const auto& [message_name, declarations_name] : files->second) {
    std::unique_ptr<io::ZeroCopyInputStream> input(
        source_tree_->Open(declarations_name));
    if (input == nullptr) continue;
    SingleFileErrorCollector errors(declarations_name, error_collector_);
    TextFormat::Parser text_parser;
    text_parser.RecordErrorsTo(&errors);
    ExtensionRangeOptions options;
    if (!text_parser.Parse(input.get(), &options)) return false;

    DescriptorProto* message = nullptr;
    for (DescriptorProto& candidate : *output->mutable_message_type()) {
      if (candidate.name() == message_name) message = &candidate;
    }
    if (message == nullptr) {
      errors.RecordError(1, 1,
                         absl::StrCat("Message ", message_name, " not found in ",
                                      filename, "."));
      return false;
    }
    if (options.declaration().empty()) continue;
    // The pool finds out whether the other ones are in the same range.
    const int number = options.declaration(0).number();
    DescriptorProto::ExtensionRange* range = nullptr;
    for (auto& candidate : *message->mutable_extension_range()) {
      if (candidate.start() <= number && number < candidate.end()) {
        range = &candidate;
      }
    }
    if (range == nullptr) {
      errors.RecordError(
          1, 1,
          absl::StrCat("No extension range found for number ", number,
                       " in message ", message_name, "."));
      return false;
    }
    range->mutable_options()->mutable_declaration()->MergeFrom(
        options.declaration());
  }
  return true;
}

SourceTreeDescriptorDatabase::ValidationErrorCollector::
    ValidationErrorCollector(SourceTreeDescriptorDatabase* owner)
    : owner_(owner) {}

SourceTreeDescriptorDatabase::ValidationErrorCollector::
    ~ValidationErrorCollector() = default;

void SourceTreeDescriptorDatabase::ValidationErrorCollector::RecordError(
    absl::string_view filename, absl::string_view element_name,
    const Message* descriptor, ErrorLocation location,
    absl::string_view message) {
  if (owner_->error_collector_ == nullptr) return;
  int line, column;
  if (location == DescriptorPool::ErrorCollector::IMPORT) {
    owner_->source_locations_.FindImport(descriptor, element_name, &line,
                                         &column);
  } else {
    owner_->source_locations_.Find(descriptor, location, &line, &column);
  }
  owner_->error_collector_->RecordError(filename, line, column, message);
}

void SourceTreeDescriptorDatabase::ValidationErrorCollector::RecordWarning(
    absl::string_view filename, absl::string_view element_name,
    const Message* descriptor, ErrorLocation location,
    absl::string_view message) {
  if (owner_->error_collector_ == nullptr) return;
  int line, column;
  if (location == DescriptorPool::ErrorCollector::IMPORT) {
    owner_->source_locations_.FindImport(descriptor, element_name, &line,
                                         &column);
  } else {
    owner_->source_locations_.Find(descriptor, location, &line, &column);
  }
  owner_->error_collector_->RecordWarning(filename, line, column, message);
}

Importer::Importer(SourceTree* source_tree,
                   MultiFileErrorCollector* error_collector)
    : database_(source_tree),
      pool_(&database_, database_.GetValidationErrorCollector()) {
  pool_.EnforceWeakDependencies(true);
  database_.RecordErrorsTo(error_collector);
  protoc_rs::GetImporters().Add(this);
}

Importer::~Importer() { protoc_rs::GetImporters().Remove(this); }

const FileDescriptor* Importer::Import(const std::string& filename) {
  const bool has_declarations =
      !(database_.*Get(protoc_rs::DatabaseDeclarations())).empty();
  const protoc_rs::PoolSettings settings(pool_);
  if (has_declarations || !settings.is_supported()) {
    protoc_rs_count_official_pool();
    return pool_.FindFileByName(filename);
  }

  MultiFileErrorCollector* collector =
      database_.*Get(protoc_rs::DatabaseErrors());
  auto report = [&](const ProtocRsSourceMessage& message) {
    if (collector == nullptr) return;
    const absl::string_view file = protoc_rs::ToView(message.file);
    const absl::string_view text = protoc_rs::ToView(message.text);
    if (message.is_warning) {
      collector->RecordWarning(file, message.line, message.column, text);
    } else {
      collector->RecordError(file, message.line, message.column, text);
    }
  };
  const ProtocRsSourceTree tree = {
      database_.*Get(protoc_rs::DatabaseTree()),
      protoc_rs::ReadFile};
  if (!protoc_rs_importer_import(protoc_rs::GetImporters().Find(this),
                                 protoc_rs::ToBytes(filename), tree,
                                 settings.get(),
                                 protoc_rs::SourceReporterFor(report))) {
    return nullptr;
  }

  database_.RecordErrorsTo(nullptr);
  const FileDescriptor* file = pool_.FindFileByName(filename);
  database_.RecordErrorsTo(collector);
  if (file == nullptr && collector != nullptr) {
    collector->RecordError(
        filename, -1, 0,
        "protoc-rs accepts this file, but the official code does not.");
  }
  return file;
}

void Importer::AddDirectInputFile(absl::string_view file_name, bool is_error) {
  pool_.AddDirectInputFile(file_name, is_error);
}

void Importer::ClearDirectInputFiles() { pool_.ClearDirectInputFiles(); }

MultiFileErrorCollector::~MultiFileErrorCollector() = default;

SourceTree::~SourceTree() = default;

std::string SourceTree::GetLastErrorMessage() { return "File not found."; }

DiskSourceTree::DiskSourceTree() = default;

DiskSourceTree::~DiskSourceTree() = default;

void DiskSourceTree::MapPath(absl::string_view virtual_path,
                             absl::string_view disk_path) {
  mappings_.emplace_back(std::string(virtual_path), std::string(disk_path));
}

DiskSourceTree::DiskFileToVirtualFileResult
DiskSourceTree::DiskFileToVirtualFile(absl::string_view disk_file,
                                      std::string* virtual_file,
                                      std::string* shadowing_disk_file) {
  const std::vector<ProtocRsMapping> mappings =
      protoc_rs::ToMappings(mappings_);
  shadowing_disk_file->clear();
  return static_cast<DiskFileToVirtualFileResult>(protoc_rs_virtual_file(
      mappings.data(), mappings.size(), protoc_rs::ToBytes(disk_file),
      protoc_rs::SinkFor(virtual_file),
      protoc_rs::SinkFor(shadowing_disk_file)));
}

bool DiskSourceTree::VirtualFileToDiskFile(absl::string_view virtual_file,
                                           std::string* disk_file) {
  std::unique_ptr<io::ZeroCopyInputStream> stream(
      OpenVirtualFile(virtual_file, disk_file));
  return stream != nullptr;
}

io::ZeroCopyInputStream* DiskSourceTree::Open(absl::string_view filename) {
  return OpenVirtualFile(filename, nullptr);
}

std::string DiskSourceTree::GetLastErrorMessage() {
  return last_error_message_;
}

io::ZeroCopyInputStream* DiskSourceTree::OpenVirtualFile(
    absl::string_view virtual_file, std::string* disk_file) {
  const std::vector<ProtocRsMapping> mappings =
      protoc_rs::ToMappings(mappings_);
  std::string result;
  if (!protoc_rs_disk_file(mappings.data(), mappings.size(),
                           protoc_rs::ToBytes(virtual_file),
                           protoc_rs::SinkFor(&result))) {
    last_error_message_ = result;
    return nullptr;
  }
  if (disk_file != nullptr) *disk_file = result;
  return OpenDiskFile(result);
}

io::ZeroCopyInputStream* DiskSourceTree::OpenDiskFile(
    absl::string_view filename) {
  const std::string name(filename);
  int descriptor;
  do {
    descriptor = open(name.c_str(), O_RDONLY);
  } while (descriptor < 0 && errno == EINTR);
  if (descriptor < 0) return nullptr;
  auto* stream = new io::FileInputStream(descriptor);
  stream->SetCloseOnDelete(true);
  return stream;
}

}  // namespace compiler
}  // namespace protobuf
}  // namespace google
