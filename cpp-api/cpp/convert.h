// Conversions between C++ types and those of `protoc_rs.h`.

#ifndef PROTOC_RS_CPP_API_CONVERT_H_
#define PROTOC_RS_CPP_API_CONVERT_H_

#include <string>
#include <type_traits>
#include <vector>

#include "absl/container/flat_hash_set.h"
#include "absl/strings/string_view.h"
#include "absl/types/span.h"
#include "google/protobuf/descriptor.h"
#include "google/protobuf/descriptor.pb.h"
#include "google/protobuf/message.h"
#include "protoc_rs.h"

namespace protoc_rs {

inline ProtocRsBytes ToBytes(absl::string_view text) {
  return {text.data(), text.size()};
}

inline absl::string_view ToView(ProtocRsBytes bytes) {
  return {bytes.data, bytes.size};
}

// Writes to `target`, which must outlive the sink.
inline ProtocRsSink SinkFor(std::string* target) {
  return {target, [](void* context, ProtocRsBytes bytes) {
            static_cast<std::string*>(context)->assign(bytes.data, bytes.size);
          }};
}

// A sink for results that nobody asked for.
inline ProtocRsSink NullSink() {
  return {nullptr, [](void*, ProtocRsBytes) {}};
}

// A callback for a C++ function object, which must outlive it.
template <typename Callback, typename Argument, typename Function>
Callback CallbackFor(Function& function) {
  return {&function, [](void* context, const Argument* argument) {
            (*static_cast<Function*>(context))(*argument);
          }};
}

template <typename Function>
ProtocRsSourceReporter SourceReporterFor(Function& function) {
  return CallbackFor<ProtocRsSourceReporter, ProtocRsSourceMessage>(function);
}

template <typename Function>
ProtocRsPositionReporter PositionReporterFor(Function& function) {
  return CallbackFor<ProtocRsPositionReporter, ProtocRsElementPosition>(
      function);
}

template <typename Function>
ProtocRsElementReporter ElementReporterFor(Function& function) {
  return CallbackFor<ProtocRsElementReporter, ProtocRsElementMessage>(function);
}

// Gives `Get(Tag())` access to a private member, which is allowed in an
// explicit instantiation.
template <typename Tag, typename Tag::Type kMember>
struct Access {
  friend typename Tag::Type Get(Tag) { return kMember; }
};

#define PROTOC_RS_ACCESS(Tag, MemberType, Member)  \
  struct Tag {                                     \
    using Type = MemberType;                       \
    friend Type Get(Tag);                          \
  };                                               \
  template struct Access<Tag, &Member>;

// Finds the message that a path of field numbers and indexes leads to. The
// path may end at a field that is no message: then it is the one before it.
const google::protobuf::Message* FindByPath(const google::protobuf::Message& root,
                                  absl::Span<const int32_t> path);

// Collects files so that each one comes after its imports.
class FileCollection {
 public:
  void Add(const google::protobuf::FileDescriptor* file);

  const google::protobuf::FileDescriptorSet& files() const { return files_; }

  std::string Serialize() const { return files_.SerializePartialAsString(); }

 private:
  absl::flat_hash_set<const google::protobuf::FileDescriptor*> seen_;
  google::protobuf::FileDescriptorSet files_;
};

// Adds the files that were built in a pool. Those of a database or of the
// generated pool are not known.
void AddBuiltFiles(const google::protobuf::DescriptorPool* pool, FileCollection* files);

// The settings of a pool.
class PoolSettings {
 public:
  explicit PoolSettings(const google::protobuf::DescriptorPool& pool);
  PoolSettings(const PoolSettings&) = delete;
  PoolSettings& operator=(const PoolSettings&) = delete;

  // Is valid as long as this object, and as the pool does not change.
  const ProtocRsPoolSettings& get() const { return settings_; }

  // Whether the pool has settings that `protoc` never uses and that the
  // library does not know.
  bool is_supported() const { return is_supported_; }

 private:
  std::string feature_defaults_;
  std::vector<ProtocRsDirectInput> direct_inputs_;
  ProtocRsPoolSettings settings_;
  bool is_supported_;
};

}  // namespace protoc_rs

#endif  // PROTOC_RS_CPP_API_CONVERT_H_
