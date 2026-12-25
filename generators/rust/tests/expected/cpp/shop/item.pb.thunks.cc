#include "shop/item.pb.h"
#include "google/protobuf/map.h"
#include "google/protobuf/repeated_field.h"
#include "google/protobuf/repeated_ptr_field.h"
#include "rust/cpp_kernel/serialized_data.h"
#include "rust/cpp_kernel/strings.h"
// Must be included last.
#include "google/protobuf/port_def.inc"

    PROTOBUF_IGNORE_DEPRECATION_START
// shop.Item
extern "C" {
void* proto2_rust_thunk_Message_shop_Item_new() { return new ::shop::Item(); }

const google::protobuf::MessageLite* proto2_rust_thunk_Message_shop_Item_default_instance() {
  return &::shop::Item::default_instance();
}
bool proto2_rust_thunk_shop_Item_name_has(::shop::Item* msg) {
  return msg->has_name();
}
void proto2_rust_thunk_shop_Item_name_clear(::shop::Item* msg) { msg->clear_name(); }
::google::protobuf::rust::PtrAndLen proto2_rust_thunk_shop_Item_name_get(const ::shop::Item* msg) {
  absl::string_view val = msg->name();
  return ::google::protobuf::rust::PtrAndLen{val.data(), val.size()};
}
void proto2_rust_thunk_shop_Item_name_set(::shop::Item* msg, std::string* s) {
  msg->set_name(std::move(*s));
  delete s;
}

bool proto2_rust_thunk_shop_Item_kind_has(::shop::Item* msg) {
  return msg->has_kind();
}
void proto2_rust_thunk_shop_Item_kind_clear(::shop::Item* msg) { msg->clear_kind(); }
::shop::Item_Kind proto2_rust_thunk_shop_Item_kind_get(const ::shop::Item* msg) {
  return msg->kind();
}
void proto2_rust_thunk_shop_Item_kind_set(::shop::Item* msg, ::shop::Item_Kind val) {
  msg->set_kind(val);
}

bool proto2_rust_thunk_shop_Item_picture_has(::shop::Item* msg) {
  return msg->has_picture();
}
void proto2_rust_thunk_shop_Item_picture_clear(::shop::Item* msg) { msg->clear_picture(); }
bool proto2_rust_thunk_shop_Item_picture_cord_is_flat(::shop::Item* msg) {
  const absl::Cord& cord = msg->picture();
  return cord.TryFlat().has_value();
}
::google::protobuf::rust::PtrAndLen proto2_rust_thunk_shop_Item_picture_get_cord_borrowed(::shop::Item* msg) {
  const absl::Cord& cord = msg->picture();
  absl::string_view s = cord.TryFlat().value();
  return ::google::protobuf::rust::PtrAndLen{s.data(), s.size()};
}
std::string* proto2_rust_thunk_shop_Item_picture_get_cord_owned(::shop::Item* msg) {
  const absl::Cord& cord = msg->picture();
  std::string* owned = new std::string();
  absl::CopyCordToString(cord, owned);
  return owned;
}
void proto2_rust_thunk_shop_Item_picture_set(::shop::Item* msg, std::string* s) {
  msg->set_picture(absl::Cord(std::move(*s)));
  delete s;
}

const void* proto2_rust_thunk_shop_Item_parts_get(const ::shop::Item* msg) {
  return &msg->parts();
}
void* proto2_rust_thunk_shop_Item_parts_get_mut(::shop::Item* msg) { return msg->mutable_parts(); }
void proto2_rust_thunk_shop_Item_parts_set(
    ::shop::Item* msg,
    ::google::protobuf::internal::UntypedMapBase* value) {
  ::google::protobuf::internal::RustMapHelper::DestructiveMove(
      msg->mutable_parts(), value);
}

google::protobuf::RepeatedField<int>* proto2_rust_thunk_shop_Item_other_kinds_get_mut(
    ::shop::Item* msg) {
  return msg->mutable_other_kinds();
}
const google::protobuf::RepeatedField<int>* proto2_rust_thunk_shop_Item_other_kinds_get(
    const ::shop::Item* msg) {
  return &msg->other_kinds();
}
void proto2_rust_thunk_shop_Item_other_kinds_move_set(
    ::shop::Item* msg,
    google::protobuf::RepeatedField<int>* value) {
  *msg->mutable_other_kinds() = std::move(*value);
  delete value;
}

bool proto2_rust_thunk_shop_Item_weight_has(::shop::Item* msg) {
  return msg->has_weight();
}
void proto2_rust_thunk_shop_Item_weight_clear(::shop::Item* msg) { msg->clear_weight(); }
double proto2_rust_thunk_shop_Item_weight_get(const ::shop::Item* msg) {
  return msg->weight();
}
void proto2_rust_thunk_shop_Item_weight_set(::shop::Item* msg, double val) {
  msg->set_weight(val);
}

bool proto2_rust_thunk_shop_Item_code_has(::shop::Item* msg) {
  return msg->has_code();
}
void proto2_rust_thunk_shop_Item_code_clear(::shop::Item* msg) { msg->clear_code(); }
::int64_t proto2_rust_thunk_shop_Item_code_get(const ::shop::Item* msg) {
  return msg->code();
}
void proto2_rust_thunk_shop_Item_code_set(::shop::Item* msg, ::int64_t val) {
  msg->set_code(val);
}

bool proto2_rust_thunk_shop_Item_set_has(::shop::Item* msg) {
  return msg->has_set();
}
void proto2_rust_thunk_shop_Item_set_clear(::shop::Item* msg) { msg->clear_set(); }
const void* proto2_rust_thunk_shop_Item_set_get(const ::shop::Item* msg) {
  return static_cast<const void*>(&msg->set());
}
void* proto2_rust_thunk_shop_Item_set_get_mut(::shop::Item* msg) {
  return static_cast<void*>(msg->mutable_set());
}
void proto2_rust_thunk_shop_Item_set_set(::shop::Item* msg, ::shop::Item* sub_msg) {
  msg->set_allocated_set(sub_msg);
}

::shop::Item::TypeCase proto2_rust_thunk_shop_Item_type_case(::shop::Item* msg) {
  return msg->type_case();
}
}  //extern "C"

PROTOBUF_IGNORE_DEPRECATION_STOP

#include "google/protobuf/port_undef.inc"
