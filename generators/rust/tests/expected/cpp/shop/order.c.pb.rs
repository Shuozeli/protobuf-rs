const _: () = ::protobuf::__internal::assert_compatible_gencode_version("0.37.1-release");
#[allow(non_camel_case_types)]
pub struct Order {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<Order>
}

impl ::protobuf::Message for Order {
  type MessageView<'msg> = OrderView<'msg>;
  type MessageMut<'msg> = OrderMut<'msg>;
}

impl ::std::default::Default for Order {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for Order {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    ::protobuf::__internal::runtime::debug_string(self.raw_msg(), f)
  }
}

// SAFETY:
// - `Order` is `Sync` because it does not implement interior mutability.
//    Neither does `OrderMut`.
unsafe impl ::std::marker::Sync for Order {}

// SAFETY:
// - `Order` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for Order {}

impl ::protobuf::Proxied for Order {
  type View<'msg> = OrderView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for Order {}

impl ::protobuf::MutProxied for Order {
  type Mut<'msg> = OrderMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct OrderView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Order>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for OrderView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for OrderView<'msg> {
  type Message = Order;
}

impl ::std::fmt::Debug for OrderView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    ::protobuf::__internal::runtime::debug_string(self.raw_msg(), f)
  }
}

impl ::std::default::Default for OrderView<'_> {
  fn default() -> OrderView<'static> {
    unsafe {
      ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(proto2_rust_thunk_Message_Order_default_instance())
    }
    .into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, Order>> for OrderView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Order>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> OrderView<'msg> {
  fn raw_msg(&self) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }

  pub fn to_owned(&self) -> Order {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // item: optional message shop.Item
  pub fn has_item(self) -> bool {
    unsafe {
      proto2_rust_thunk_Order_item_has(self.raw_msg())
    }
  }
  pub fn item_opt(self) -> ::std::option::Option<super::shop_item_proto::ItemView<'msg>> {
    self.has_item().then(|| self.item())
  }
  pub fn item(self) -> super::shop_item_proto::ItemView<'msg> {
    let submsg = unsafe { proto2_rust_thunk_Order_item_get(self.raw_msg()) };
    let inner = unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(submsg) };
    inner.into()
  }

  // status: optional enum Status
  pub fn has_status(self) -> bool {
    unsafe {
      proto2_rust_thunk_Order_status_has(self.raw_msg())
    }
  }
  pub fn status_opt(self) -> ::std::option::Option<super::shop_order_proto::Status> {
    self.has_status().then(|| self.status())
  }
  pub fn status(self) -> super::shop_order_proto::Status {
    unsafe { proto2_rust_thunk_Order_status_get(self.raw_msg()) }
  }

  // has_item: repeated string
  pub fn has_item_3(self) -> ::protobuf::RepeatedView<'msg, ::protobuf::ProtoString> {
    unsafe {
      ::protobuf::RepeatedView::from_raw(
        ::protobuf::__internal::Private,
        proto2_rust_thunk_Order_has_item_get(self.raw_msg()),
      )
    }
  }

}

// SAFETY:
// - `OrderView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for OrderView<'_> {}

// SAFETY:
// - `OrderView` is `Send` because while its alive a `OrderMut` cannot.
// - `OrderView` does not use thread-local data.
unsafe impl ::std::marker::Send for OrderView<'_> {}

impl<'msg> ::protobuf::AsView for OrderView<'msg> {
  type Proxied = Order;
  fn as_view(&self) -> ::protobuf::View<'msg, Order> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for OrderView<'msg> {
  fn into_view<'shorter>(self) -> OrderView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<Order> for OrderView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Order {
    let dst = Order::new();
    unsafe { ::protobuf::__internal::runtime::proto2_rust_Message_copy_from(dst.inner.raw(), self.inner.raw()) };
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<Order> for OrderMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Order {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::runtime::CppMapTypeConversions for Order {
    fn get_prototype() -> ::protobuf::__internal::runtime::FfiMapValue {
        ::protobuf::__internal::runtime::FfiMapValue::make_message(<OrderView as ::std::default::Default>::default().raw_msg())
    }

    fn to_map_value(self) -> ::protobuf::__internal::runtime::FfiMapValue {
        ::protobuf::__internal::runtime::FfiMapValue::make_message(std::mem::ManuallyDrop::new(self).raw_msg())
    }

    unsafe fn from_map_value<'b>(value: ::protobuf::__internal::runtime::FfiMapValue) -> OrderView<'b> {
        debug_assert_eq!(value.tag, ::protobuf::__internal::runtime::FfiMapValueTag::Message);
        unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(value.val.m).into() }
    }

    unsafe fn mut_from_map_value<'b>(value: ::protobuf::__internal::runtime::FfiMapValue) -> OrderMut<'b> {
        debug_assert_eq!(value.tag, ::protobuf::__internal::runtime::FfiMapValueTag::Message);
        let inner = unsafe { ::protobuf::__internal::runtime::MessageMutInner::wrap_raw(value.val.m) };
        OrderMut { inner }
    }
}
impl ::protobuf::__internal::EntityType for Order {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for OrderView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for OrderMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct OrderMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Order>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for OrderMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for OrderMut<'msg> {
  type Message = Order;
}

impl ::std::fmt::Debug for OrderMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    ::protobuf::__internal::runtime::debug_string(self.raw_msg(), f)
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, Order>> for OrderMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Order>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> OrderMut<'msg> {
  fn raw_msg(&self) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, Order> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> Order {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // item: optional message shop.Item
  pub fn has_item(&self) -> bool {
    unsafe {
      proto2_rust_thunk_Order_item_has(self.raw_msg())
    }
  }
  pub fn clear_item(&mut self) {
    unsafe { proto2_rust_thunk_Order_item_clear(self.raw_msg()) }
  }
  pub fn item_opt(&self) -> ::std::option::Option<super::shop_item_proto::ItemView<'_>> {
    self.has_item().then(|| self.item())
  }
  pub fn item(&self) -> super::shop_item_proto::ItemView<'_> {
    let submsg = unsafe { proto2_rust_thunk_Order_item_get(self.raw_msg()) };
    let inner = unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(submsg) };
    inner.into()
  }
  pub fn item_mut(&mut self) -> super::shop_item_proto::ItemMut<'_> {
     let raw_msg = unsafe { proto2_rust_thunk_Order_item_get_mut(self.raw_msg()) };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         raw_msg
     ).into()
  }
  pub fn set_item(&mut self,
    val: impl ::protobuf::IntoProxied<super::shop_item_proto::Item>) {

    let mut val = val.into_proxied(::protobuf::__internal::Private);
    unsafe {
      proto2_rust_thunk_Order_item_set(
        self.inner.raw(),
        ::protobuf::__internal::runtime::CppGetRawMessageMut::get_raw_message_mut(&mut val, ::protobuf::__internal::Private));
    }
    // Prevent the memory from being deallocated. The setter
    // transfers ownership of the memory to the parent message.
    let _ = std::mem::ManuallyDrop::new(val);
  }

  // status: optional enum Status
  pub fn has_status(&self) -> bool {
    unsafe {
      proto2_rust_thunk_Order_status_has(self.raw_msg())
    }
  }
  pub fn clear_status(&mut self) {
    unsafe { proto2_rust_thunk_Order_status_clear(self.raw_msg()) }
  }
  pub fn status_opt(&self) -> ::std::option::Option<super::shop_order_proto::Status> {
    self.has_status().then(|| self.status())
  }
  pub fn status(&self) -> super::shop_order_proto::Status {
    unsafe { proto2_rust_thunk_Order_status_get(self.raw_msg()) }
  }
  pub fn set_status(&mut self, val: super::shop_order_proto::Status) {
    unsafe { proto2_rust_thunk_Order_status_set(self.raw_msg(), val) }
  }

  // has_item: repeated string
  pub fn has_item_3(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
    unsafe {
      ::protobuf::RepeatedView::from_raw(
        ::protobuf::__internal::Private,
        proto2_rust_thunk_Order_has_item_get(self.raw_msg()),
      )
    }
  }
  pub fn has_item_3_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
    unsafe {
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          proto2_rust_thunk_Order_has_item_get_mut(self.raw_msg()),
        ),
      )
    }
  }
  pub fn set_has_item_3(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    // Prevent the memory from being deallocated. The setter
    // transfers ownership of the memory to the parent message.
    let val = std::mem::ManuallyDrop::new(src.into_proxied(::protobuf::__internal::Private));
    unsafe {
      proto2_rust_thunk_Order_has_item_move_set(self.raw_msg(),
        val.inner(::protobuf::__internal::Private).raw());
    }
  }

}

// SAFETY:
// - `OrderMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for OrderMut<'_> {}

// SAFETY:
// - `OrderMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for OrderMut<'_> {}

impl<'msg> ::protobuf::AsView for OrderMut<'msg> {
  type Proxied = Order;
  fn as_view(&self) -> ::protobuf::View<'_, Order> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for OrderMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, Order>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for OrderMut<'msg> {
  type MutProxied = Order;
  fn as_mut(&mut self) -> OrderMut<'_> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for OrderMut<'msg> {
  fn into_mut<'shorter>(self) -> OrderMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl Order {
  pub fn new() -> Self {
    let raw = unsafe { proto2_rust_thunk_Message_Order_new() };
    let inner = unsafe { ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::wrap_raw(raw) };
    Self { inner }
  }

  fn raw_msg(&self) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, Order> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> OrderView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> OrderMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // item: optional message shop.Item
  pub fn has_item(&self) -> bool {
    unsafe {
      proto2_rust_thunk_Order_item_has(self.raw_msg())
    }
  }
  pub fn clear_item(&mut self) {
    unsafe { proto2_rust_thunk_Order_item_clear(self.raw_msg()) }
  }
  pub fn item_opt(&self) -> ::std::option::Option<super::shop_item_proto::ItemView<'_>> {
    self.has_item().then(|| self.item())
  }
  pub fn item(&self) -> super::shop_item_proto::ItemView<'_> {
    let submsg = unsafe { proto2_rust_thunk_Order_item_get(self.raw_msg()) };
    let inner = unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(submsg) };
    inner.into()
  }
  pub fn item_mut(&mut self) -> super::shop_item_proto::ItemMut<'_> {
     let raw_msg = unsafe { proto2_rust_thunk_Order_item_get_mut(self.raw_msg()) };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         raw_msg
     ).into()
  }
  pub fn set_item(&mut self,
    val: impl ::protobuf::IntoProxied<super::shop_item_proto::Item>) {

    let mut val = val.into_proxied(::protobuf::__internal::Private);
    unsafe {
      proto2_rust_thunk_Order_item_set(
        self.inner.raw(),
        ::protobuf::__internal::runtime::CppGetRawMessageMut::get_raw_message_mut(&mut val, ::protobuf::__internal::Private));
    }
    // Prevent the memory from being deallocated. The setter
    // transfers ownership of the memory to the parent message.
    let _ = std::mem::ManuallyDrop::new(val);
  }

  // status: optional enum Status
  pub fn has_status(&self) -> bool {
    unsafe {
      proto2_rust_thunk_Order_status_has(self.raw_msg())
    }
  }
  pub fn clear_status(&mut self) {
    unsafe { proto2_rust_thunk_Order_status_clear(self.raw_msg()) }
  }
  pub fn status_opt(&self) -> ::std::option::Option<super::shop_order_proto::Status> {
    self.has_status().then(|| self.status())
  }
  pub fn status(&self) -> super::shop_order_proto::Status {
    unsafe { proto2_rust_thunk_Order_status_get(self.raw_msg()) }
  }
  pub fn set_status(&mut self, val: super::shop_order_proto::Status) {
    unsafe { proto2_rust_thunk_Order_status_set(self.raw_msg(), val) }
  }

  // has_item: repeated string
  pub fn has_item_3(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
    unsafe {
      ::protobuf::RepeatedView::from_raw(
        ::protobuf::__internal::Private,
        proto2_rust_thunk_Order_has_item_get(self.raw_msg()),
      )
    }
  }
  pub fn has_item_3_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
    unsafe {
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          proto2_rust_thunk_Order_has_item_get_mut(self.raw_msg()),
        ),
      )
    }
  }
  pub fn set_has_item_3(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    // Prevent the memory from being deallocated. The setter
    // transfers ownership of the memory to the parent message.
    let val = std::mem::ManuallyDrop::new(src.into_proxied(::protobuf::__internal::Private));
    unsafe {
      proto2_rust_thunk_Order_has_item_move_set(self.raw_msg(),
        val.inner(::protobuf::__internal::Private).raw());
    }
  }

}  // impl Order

impl ::std::ops::Drop for Order {
  #[inline]
  fn drop(&mut self) {
    unsafe { ::protobuf::__internal::runtime::proto2_rust_Message_delete(self.raw_msg()); }
  }
}

impl ::std::clone::Clone for Order {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for Order {
  type Proxied = Self;
  fn as_view(&self) -> OrderView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for Order {
  type MutProxied = Self;
  fn as_mut(&mut self) -> OrderMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::CppGetRawMessageMut for OrderMut<'_> {
  fn get_raw_message_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }
}

unsafe impl ::protobuf::__internal::runtime::CppGetRawMessage for OrderView<'_> {
  fn get_raw_message(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }
}

unsafe extern "C" {
  fn proto2_rust_thunk_Message_Order_new() -> ::protobuf::__internal::runtime::RawMessage;
  fn proto2_rust_thunk_Message_Order_default_instance() -> ::protobuf::__internal::runtime::RawMessage;
  fn proto2_rust_thunk_Order_item_has(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> bool;
  fn proto2_rust_thunk_Order_item_clear(raw_msg: ::protobuf::__internal::runtime::RawMessage);
  fn proto2_rust_thunk_Order_item_get(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> ::protobuf::__internal::runtime::RawMessage;
  fn proto2_rust_thunk_Order_item_get_mut(raw_msg: ::protobuf::__internal::runtime::RawMessage)
     -> ::protobuf::__internal::runtime::RawMessage;
  fn proto2_rust_thunk_Order_item_set(raw_msg: ::protobuf::__internal::runtime::RawMessage,
                    field_msg: ::protobuf::__internal::runtime::RawMessage);

  fn proto2_rust_thunk_Order_status_has(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> bool;
  fn proto2_rust_thunk_Order_status_clear(raw_msg: ::protobuf::__internal::runtime::RawMessage);
  fn proto2_rust_thunk_Order_status_get(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> super::shop_order_proto::Status;
  fn proto2_rust_thunk_Order_status_set(raw_msg: ::protobuf::__internal::runtime::RawMessage, val: super::shop_order_proto::Status);

  fn proto2_rust_thunk_Order_has_item_get_mut(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> ::protobuf::__internal::runtime::RawRepeatedField;
  fn proto2_rust_thunk_Order_has_item_get(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> ::protobuf::__internal::runtime::RawRepeatedField;
  fn proto2_rust_thunk_Order_has_item_move_set(raw_msg: ::protobuf::__internal::runtime::RawMessage, value: ::protobuf::__internal::runtime::RawRepeatedField);

}

impl<'a> OrderMut<'a> {
  pub unsafe fn __unstable_wrap_cpp_grant_permission_to_break(
      msg: &'a mut *mut ::std::ffi::c_void) -> Self {
    let raw = ::protobuf::__internal::runtime::RawMessage::new(*msg as *mut _).unwrap();
    let inner = unsafe { ::protobuf::__internal::runtime::MessageMutInner::wrap_raw(raw) };
    Self { inner }
  }
  pub fn __unstable_cpp_repr_grant_permission_to_break(self) -> *mut ::std::ffi::c_void {
    self.raw_msg().as_ptr() as *mut _
  }
}

impl<'a> OrderView<'a> {
  pub fn __unstable_wrap_cpp_grant_permission_to_break(
    msg: &'a *const ::std::ffi::c_void) -> Self {
    let raw = ::protobuf::__internal::runtime::RawMessage::new(*msg as *mut _).unwrap();
    let inner = unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(raw) };
    inner.into()
  }
  pub fn __unstable_cpp_repr_grant_permission_to_break(self) -> *const ::std::ffi::c_void {
    self.inner.raw().as_ptr() as *const _
  }
}

impl ::protobuf::OwnedMessageInterop for Order {
  unsafe fn __unstable_take_ownership_of_raw_message(msg: *mut ::std::ffi::c_void) -> Self {
    let raw = ::protobuf::__internal::runtime::RawMessage::new(msg as *mut _).unwrap();
    let inner = unsafe { ::protobuf::__internal::runtime::OwnedMessageInner::<Order>::wrap_raw(raw) };
    Self { inner }
  }

  fn __unstable_leak_raw_message(self) -> *mut ::std::ffi::c_void {
    let s = ::std::mem::ManuallyDrop::new(self);
    s.raw_msg().as_ptr() as *mut _
  }
}

impl<'a> ::protobuf::MessageViewInterop<'a> for OrderView<'a> {
  unsafe fn __unstable_wrap_raw_message(
    msg: &'a *const ::std::ffi::c_void) -> Self {
    let raw = ::protobuf::__internal::runtime::RawMessage::new(*msg as *mut _).unwrap();
    let inner = unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(raw) };
    inner.into()
  }
  unsafe fn __unstable_wrap_raw_message_unchecked_lifetime(
    msg: *const ::std::ffi::c_void) -> Self {
    let raw = ::protobuf::__internal::runtime::RawMessage::new(msg as *mut _).unwrap();
    let inner = unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(raw) };
    inner.into()
  }
  fn __unstable_as_raw_message(&self) -> *const ::std::ffi::c_void {
    self.inner.raw().as_ptr() as *const _
  }
}
impl ::protobuf::MessageDescriptorInterop for Order {
  fn __unstable_get_descriptor() -> *const ::std::ffi::c_void {
    unsafe { ::protobuf::__internal::runtime::proto2_rust_Message_get_descriptor(<OrderView as ::std::default::Default>::default().raw_msg()) }
  }
}
impl ::protobuf::WithReflection for Order {}

#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Status(i32);

#[allow(non_upper_case_globals)]
impl Status {
  pub const Open: Status = Status(0);
  pub const Sent: Status = Status(300);

  fn constant_name(&self) -> ::std::option::Option<&'static str> {
    #[allow(unreachable_patterns)] // In the case of aliases, just emit them all and let the first one match.
    Some(match self.0 {
      0 => "Open",
      300 => "Sent",
      _ => return None
    })
  }

  /// Returns the numeric value of this enum value, as declared in the
  /// .proto file.
  ///
  /// Unlike the `Into<i32>` impl, this is a `const fn`, so it can be
  /// used to initialize constants and statics.
  pub const fn number(self) -> i32 {
    self.0
  }
}

impl ::std::convert::From<Status> for i32 {
  fn from(val: Status) -> i32 {
    val.0
  }
}

impl ::std::convert::From<i32> for Status {
  fn from(val: i32) -> Status {
    Self(val)
  }
}

impl ::std::default::Default for Status {
  fn default() -> Self {
    Self(0)
  }
}

impl ::std::fmt::Debug for Status {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    if let Some(constant_name) = self.constant_name() {
      write!(f, "Status::{}", constant_name)
    } else {
      write!(f, "Status::from({})", self.0)
    }
  }
}

impl ::protobuf::IntoProxied<i32> for Status {
  fn into_proxied(self, _: ::protobuf::__internal::Private) -> i32 {
    self.0
  }
}

impl ::protobuf::__internal::SealedInternal for Status {}

impl ::protobuf::Proxied for Status {
  type View<'a> = Status;
}

impl ::protobuf::AsView for Status {
  type Proxied = Status;

  fn as_view(&self) -> Status {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for Status {
  fn into_view<'shorter>(self) -> Status where 'msg: 'shorter {
    self
  }
}

// SAFETY: this is an enum type
unsafe impl ::protobuf::__internal::Enum for Status {
  const NAME: &'static str = "Status";

  fn is_known(value: i32) -> bool {
    matches!(value, 0|300)
  }
}

impl ::protobuf::__internal::runtime::CppMapTypeConversions for Status {
    fn get_prototype() -> ::protobuf::__internal::runtime::FfiMapValue {
        Self::to_map_value(Self::default())
    }

    fn to_map_value(self) -> ::protobuf::__internal::runtime::FfiMapValue {
        ::protobuf::__internal::runtime::FfiMapValue::make_u32(self.0 as u32)
    }

    unsafe fn from_map_value<'a>(value: ::protobuf::__internal::runtime::FfiMapValue) -> ::protobuf::View<'a, Self> {
        debug_assert_eq!(value.tag, ::protobuf::__internal::runtime::FfiMapValueTag::U32);
        Status(unsafe { value.val.u as i32 })
    }
}
impl ::protobuf::__internal::EntityType for Status {
    type Tag = ::protobuf::__internal::entity_tag::EnumTag;
}

unsafe impl ::protobuf::Singular for Status {
  fn repeated_new(_private: ::protobuf::__internal::Private) -> ::protobuf::Repeated<Self> {
    ::protobuf::__internal::runtime::new_enum_repeated()
  }

  unsafe fn repeated_free(_private: ::protobuf::__internal::Private, f: &mut ::protobuf::Repeated<Self>) {
    unsafe { ::protobuf::__internal::runtime::free_enum_repeated(f) }
  }

  fn repeated_len(_private: ::protobuf::__internal::Private, r: ::protobuf::View<::protobuf::Repeated<Self>>) -> usize {
    ::protobuf::__internal::runtime::cast_enum_repeated_view(r).len()
  }

  fn repeated_push(_private: ::protobuf::__internal::Private, r: ::protobuf::Mut<::protobuf::Repeated<Self>>, val: impl ::protobuf::IntoProxied<Status>) {
    ::protobuf::__internal::runtime::cast_enum_repeated_mut(r).push(val.into_proxied(::protobuf::__internal::Private))
  }

  fn repeated_clear(_private: ::protobuf::__internal::Private, r: ::protobuf::Mut<::protobuf::Repeated<Self>>) {
    ::protobuf::__internal::runtime::cast_enum_repeated_mut(r).clear()
  }

  unsafe fn repeated_get_unchecked(
      _private: ::protobuf::__internal::Private,
      r: ::protobuf::View<::protobuf::Repeated<Self>>,
      index: usize,
  ) -> ::protobuf::View<Status> {
    // SAFETY: In-bounds as promised by the caller.
    unsafe {
      ::protobuf::__internal::runtime::cast_enum_repeated_view(r)
        .get_unchecked(index)
        .try_into()
        .unwrap_unchecked()
    }
  }

  unsafe fn repeated_set_unchecked(
      _private: ::protobuf::__internal::Private,
      r: ::protobuf::Mut<::protobuf::Repeated<Self>>,
      index: usize,
      val: impl ::protobuf::IntoProxied<Status>,
  ) {
    // SAFETY: In-bounds as promised by the caller.
    unsafe {
      ::protobuf::__internal::runtime::cast_enum_repeated_mut(r)
        .set_unchecked(index, val.into_proxied(::protobuf::__internal::Private))
    }
  }

  fn repeated_copy_from(
      _private: ::protobuf::__internal::Private,
      src: ::protobuf::View<::protobuf::Repeated<Self>>,
      dest: ::protobuf::Mut<::protobuf::Repeated<Self>>,
  ) {
    ::protobuf::__internal::runtime::cast_enum_repeated_mut(dest)
      .copy_from(::protobuf::__internal::runtime::cast_enum_repeated_view(src))
  }

  fn repeated_reserve(
      _private: ::protobuf::__internal::Private,
      r: ::protobuf::Mut<::protobuf::Repeated<Self>>,
      additional: usize,
  ) {
      // SAFETY:
      // - `f.as_raw()` is valid.
      ::protobuf::__internal::runtime::reserve_enum_repeated_mut(r, additional);
  }
}

