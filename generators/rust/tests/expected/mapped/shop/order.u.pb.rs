const _: () = ::protobuf::__internal::assert_compatible_gencode_version("0.37.1-release");
#[allow(unused_imports)]
pub use ::shop-items::shop_item_proto::Item;
#[allow(unused_imports)]
pub use ::shop-items::shop_item_proto::ItemView;
#[allow(unused_imports)]
pub use ::shop-items::shop_item_proto::ItemMut;
// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut Order_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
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
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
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
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for OrderView<'_> {
  fn default() -> OrderView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, Order>> for OrderView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Order>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> OrderView<'msg> {

  pub fn to_owned(&self) -> Order {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // item: optional message shop.Item
  pub fn has_item(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn item_opt(self) -> ::std::option::Option<::shop-items::shop_item_proto::ItemView<'msg>> {
    self.has_item().then(|| self.item())
  }
  pub fn item(self) -> ::shop-items::shop_item_proto::ItemView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(0)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(::shop-items::shop_item_proto::ItemView::default())
  }

  // status: optional enum Status
  pub fn has_status(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn status_opt(self) -> ::std::option::Option<super::shop_order_proto::Status> {
    self.has_status().then(|| self.status())
  }
  pub fn status(self) -> super::shop_order_proto::Status {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        1, (super::shop_order_proto::Status::Open).into()
      ).try_into().unwrap()
    }
  }

  // has_item: repeated string
  pub fn has_item_3(self) -> ::protobuf::RepeatedView<'msg, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        2
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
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
    let mut dst = Order::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<Order> for OrderMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Order {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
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
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, Order>> for OrderMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Order>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> OrderMut<'msg> {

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
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn clear_item(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        0
      );
    }
  }
  pub fn item_opt(&self) -> ::std::option::Option<::shop-items::shop_item_proto::ItemView<'_>> {
    self.has_item().then(|| self.item())
  }
  pub fn item(&self) -> ::shop-items::shop_item_proto::ItemView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(0)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(::shop-items::shop_item_proto::ItemView::default())
  }
  pub fn item_mut(&mut self) -> ::shop-items::shop_item_proto::ItemMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         0, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_item(&mut self,
    val: impl ::protobuf::IntoProxied<::shop-items::shop_item_proto::Item>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val
      );
    }
  }

  // status: optional enum Status
  pub fn has_status(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn clear_status(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        1
      );
    }
  }
  pub fn status_opt(&self) -> ::std::option::Option<super::shop_order_proto::Status> {
    self.has_status().then(|| self.status())
  }
  pub fn status(&self) -> super::shop_order_proto::Status {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        1, (super::shop_order_proto::Status::Open).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_status(&mut self, val: super::shop_order_proto::Status) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_i32_at_index(
        1, val.into()
      )
    }
  }

  // has_item: repeated string
  pub fn has_item_3(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        2
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn has_item_3_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        2,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_has_item_3(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        src);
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
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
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
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn clear_item(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        0
      );
    }
  }
  pub fn item_opt(&self) -> ::std::option::Option<::shop-items::shop_item_proto::ItemView<'_>> {
    self.has_item().then(|| self.item())
  }
  pub fn item(&self) -> ::shop-items::shop_item_proto::ItemView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(0)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(::shop-items::shop_item_proto::ItemView::default())
  }
  pub fn item_mut(&mut self) -> ::shop-items::shop_item_proto::ItemMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         0, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_item(&mut self,
    val: impl ::protobuf::IntoProxied<::shop-items::shop_item_proto::Item>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val
      );
    }
  }

  // status: optional enum Status
  pub fn has_status(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn clear_status(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        1
      );
    }
  }
  pub fn status_opt(&self) -> ::std::option::Option<super::shop_order_proto::Status> {
    self.has_status().then(|| self.status())
  }
  pub fn status(&self) -> super::shop_order_proto::Status {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        1, (super::shop_order_proto::Status::Open).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_status(&mut self, val: super::shop_order_proto::Status) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_i32_at_index(
        1, val.into()
      )
    }
  }

  // has_item: repeated string
  pub fn has_item_3(&self) -> ::protobuf::RepeatedView<'_, ::protobuf::ProtoString> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        2
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<::protobuf::ProtoString>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn has_item_3_mut(&mut self) -> ::protobuf::RepeatedMut<'_, ::protobuf::ProtoString> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        2,
        self.inner.arena()
      ).expect("alloc should not fail");
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          raw_array, self.inner.arena(),
        ),
      )
    }
  }
  pub fn set_has_item_3(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<::protobuf::ProtoString>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        src);
    }
  }

}  // impl Order

impl ::std::ops::Drop for Order {
  #[inline]
  fn drop(&mut self) {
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

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for Order {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::shop_order_proto::Order_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$3.ET");
        ::protobuf::__internal::runtime::link_mini_table(
            super::shop_order_proto::Order_msg_init.0, &[<::shop-items::shop_item_proto::Item as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
            ], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::shop_order_proto::Order_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbWithReflection for Order {
  const FULL_NAME: &'static str = "Order";
  fn def_init() -> ::protobuf::__internal::runtime::DefPoolInit {
    super::shop_order_proto::shop_order_proto_def_init(::protobuf::__internal::Private)
  }
  fn message_def_cached() -> &'static ::protobuf::__internal::runtime::MessageDefCached {
    static CACHED: ::protobuf::__internal::runtime::MessageDefCached =
        ::protobuf::__internal::runtime::MessageDefCached::new();
    &CACHED
  }
}
impl ::protobuf::WithReflection for Order {}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for Order {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for Order {
  type Msg = Order;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Order> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for Order {
  type Msg = Order;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Order> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for OrderMut<'_> {
  type Msg = Order;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Order> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for OrderMut<'_> {
  type Msg = Order;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Order> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for OrderView<'_> {
  type Msg = Order;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Order> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for OrderMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}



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

impl ::protobuf::__internal::EntityType for Status {
    type Tag = ::protobuf::__internal::entity_tag::EnumTag;
}


#[doc(hidden)]
pub fn shop_order_proto_def_init(_private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::DefPoolInit {
  static INIT: ::std::sync::OnceLock<::protobuf::__internal::runtime::DefPoolInit> =
      ::std::sync::OnceLock::new();
  *INIT.get_or_init(|| {
    // SAFETY: This is the file's own name and descriptor, the inits of
    // the files it imports, and its own MiniTables in upb's layout order.
    unsafe {
      ::protobuf::__internal::runtime::build_def_init(
        c"shop/order.proto",
        super::__unstable::SHOP_ORDER_DESCRIPTOR_INFO.descriptor,
        &[
          ::shop-items::shop_item_proto::shop_item_proto_def_init(::protobuf::__internal::Private),
        ],
        &[
          <super::shop_order_proto::Order as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
        ],
        &[
        ],
        &[
        ],
      )
    }
  })
}
