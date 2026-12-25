#include "note.pb.h"
#include "google/protobuf/map.h"
#include "google/protobuf/repeated_field.h"
#include "google/protobuf/repeated_ptr_field.h"
#include "rust/cpp_kernel/serialized_data.h"
#include "rust/cpp_kernel/strings.h"
// Must be included last.
#include "google/protobuf/port_def.inc"

    PROTOBUF_IGNORE_DEPRECATION_START
// Note
extern "C" {
void* proto2_rust_thunk_Message_Note_new() { return new ::Note(); }

const google::protobuf::MessageLite* proto2_rust_thunk_Message_Note_default_instance() {
  return &::Note::default_instance();
}

}  //extern "C"

extern "C" {
void* proto2_rust_thunk_pages_ExtensionPtr() { return &::pages; }
}
extern "C" {
const void* proto2_rust_thunk_pages_get(const ::Note* msg) {
  return &msg->GetRepeatedExtension(::pages);
}
void* proto2_rust_thunk_pages_get_mut(::Note* msg) {
  return msg->MutableRepeatedExtension(::pages);
}
}
PROTOBUF_IGNORE_DEPRECATION_STOP

#include "google/protobuf/port_undef.inc"
