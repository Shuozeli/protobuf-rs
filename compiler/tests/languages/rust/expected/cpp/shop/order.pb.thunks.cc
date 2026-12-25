#include "shop/order.pb.h"
#include "shop/item.pb.h"
#include "google/protobuf/map.h"
#include "google/protobuf/repeated_field.h"
#include "google/protobuf/repeated_ptr_field.h"
#include "rust/cpp_kernel/serialized_data.h"
#include "rust/cpp_kernel/strings.h"
// Must be included last.
#include "google/protobuf/port_def.inc"

    PROTOBUF_IGNORE_DEPRECATION_START
// Order
extern "C" {
void* proto2_rust_thunk_Message_Order_new() { return new ::Order(); }

const google::protobuf::MessageLite* proto2_rust_thunk_Message_Order_default_instance() {
  return &::Order::default_instance();
}
bool proto2_rust_thunk_Order_item_has(::Order* msg) {
  return msg->has_item();
}
void proto2_rust_thunk_Order_item_clear(::Order* msg) { msg->clear_item(); }
const void* proto2_rust_thunk_Order_item_get(const ::Order* msg) {
  return static_cast<const void*>(&msg->item());
}
void* proto2_rust_thunk_Order_item_get_mut(::Order* msg) {
  return static_cast<void*>(msg->mutable_item());
}
void proto2_rust_thunk_Order_item_set(::Order* msg, ::shop::Item* sub_msg) {
  msg->set_allocated_item(sub_msg);
}

bool proto2_rust_thunk_Order_status_has(::Order* msg) {
  return msg->has_status();
}
void proto2_rust_thunk_Order_status_clear(::Order* msg) { msg->clear_status(); }
::Status proto2_rust_thunk_Order_status_get(const ::Order* msg) {
  return msg->status();
}
void proto2_rust_thunk_Order_status_set(::Order* msg, ::Status val) {
  msg->set_status(val);
}

google::protobuf::RepeatedPtrField<std::string>* proto2_rust_thunk_Order_has_item_get_mut(
    ::Order* msg) {
  return msg->mutable_has_item();
}
const google::protobuf::RepeatedPtrField<std::string>* proto2_rust_thunk_Order_has_item_get(
    const ::Order* msg) {
  return &msg->has_item();
}
void proto2_rust_thunk_Order_has_item_move_set(
    ::Order* msg,
    google::protobuf::RepeatedPtrField<std::string>* value) {
  *msg->mutable_has_item() = std::move(*value);
  delete value;
}

}  //extern "C"

// Status

PROTOBUF_IGNORE_DEPRECATION_STOP

#include "google/protobuf/port_undef.inc"
