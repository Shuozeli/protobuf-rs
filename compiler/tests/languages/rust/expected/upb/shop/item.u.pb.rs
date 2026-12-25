const _: () = ::protobuf::__internal::assert_compatible_gencode_version("0.37.1-release");
// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut shop__Item_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(non_camel_case_types)]
pub struct Item {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<Item>
}

impl ::protobuf::Message for Item {
  type MessageView<'msg> = ItemView<'msg>;
  type MessageMut<'msg> = ItemMut<'msg>;
}

impl ::std::default::Default for Item {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for Item {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

// SAFETY:
// - `Item` is `Sync` because it does not implement interior mutability.
//    Neither does `ItemMut`.
unsafe impl ::std::marker::Sync for Item {}

// SAFETY:
// - `Item` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for Item {}

impl ::protobuf::Proxied for Item {
  type View<'msg> = ItemView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for Item {}

impl ::protobuf::MutProxied for Item {
  type Mut<'msg> = ItemMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct ItemView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Item>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for ItemView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for ItemView<'msg> {
  type Message = Item;
}

impl ::std::fmt::Debug for ItemView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl ::std::default::Default for ItemView<'_> {
  fn default() -> ItemView<'static> {
    ::protobuf::__internal::runtime::MessageViewInner::default().into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, Item>> for ItemView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Item>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> ItemView<'msg> {

  pub fn to_owned(&self) -> Item {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // name: optional string
  pub fn has_name(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn name_opt(self) -> ::std::option::Option<&'msg ::protobuf::ProtoStr> {
    self.has_name().then(|| self.name())
  }
  pub fn name(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"\"new\"\n").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

  // kind: optional enum shop.Item.Kind
  pub fn has_kind(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn kind_opt(self) -> ::std::option::Option<super::shop_item_proto::item::Kind> {
    self.has_kind().then(|| self.kind())
  }
  pub fn kind(self) -> super::shop_item_proto::item::Kind {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        1, (super::shop_item_proto::item::Kind::Unknown).into()
      ).try_into().unwrap()
    }
  }

  // picture: optional bytes
  pub fn has_picture(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(2)
    }
  }
  pub fn picture_opt(self) -> ::std::option::Option<&'msg [u8]> {
    self.has_picture().then(|| self.picture())
  }
  pub fn picture(self) -> ::protobuf::View<'msg, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        2, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }

  // parts: repeated message shop.Item.PartsEntry
  #[inline]
  pub fn parts(self)
    -> ::protobuf::MapView<'msg, ::protobuf::ProtoString, super::shop_item_proto::Item> {
    unsafe {
      <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(&self, ::protobuf::__internal::Private)
        .get_map_at_index(3)
        .map_or_else(
          ::protobuf::__internal::runtime::empty_map::<::protobuf::ProtoString, super::shop_item_proto::Item>,
          |raw| ::protobuf::MapView::from_raw(::protobuf::__internal::Private, raw)
        )
    }
  }

  // other_kinds: repeated enum shop.Item.Kind
  pub fn other_kinds(self) -> ::protobuf::RepeatedView<'msg, super::shop_item_proto::item::Kind> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        4
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<super::shop_item_proto::item::Kind>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }

  // weight: optional double
  pub fn has_weight(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(5)
    }
  }
  pub fn weight_opt(self) -> ::std::option::Option<f64> {
    self.has_weight().then(|| self.weight())
  }
  pub fn weight(self) -> f64 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_f64_at_index(
        5, (f64::INFINITY).into()
      ).try_into().unwrap()
    }
  }

  // code: optional int64
  pub fn has_code(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(6)
    }
  }
  pub fn code_opt(self) -> ::std::option::Option<i64> {
    self.has_code().then(|| self.code())
  }
  pub fn code(self) -> i64 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i64_at_index(
        6, (0i64).into()
      ).try_into().unwrap()
    }
  }

  // set: optional message shop.Item
  pub fn has_set(self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(7)
    }
  }
  pub fn set_opt(self) -> ::std::option::Option<super::shop_item_proto::ItemView<'msg>> {
    self.has_set().then(|| self.set())
  }
  pub fn set(self) -> super::shop_item_proto::ItemView<'msg> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(7)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::shop_item_proto::ItemView::default())
  }

  pub fn r#type(self) -> super::shop_item_proto::item::TypeOneof<'msg> {
    match self.r#type_case() {
      super::shop_item_proto::item::TypeCase::Code =>
          super::shop_item_proto::item::TypeOneof::Code(self.code()),
      super::shop_item_proto::item::TypeCase::Set =>
          super::shop_item_proto::item::TypeOneof::Set(self.set()),
      super::shop_item_proto::item::TypeCase::not_set =>
                super::shop_item_proto::item::TypeOneof::not_set(std::marker::PhantomData)
    }
  }

  pub fn r#type_case(self) -> super::shop_item_proto::item::TypeCase {
    unsafe {
      let field_num = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(
          &self, ::protobuf::__internal::Private)
          .which_oneof_field_number_by_index(6);
      super::shop_item_proto::item::TypeCase::try_from(field_num).unwrap_unchecked()
    }
  }
}

// SAFETY:
// - `ItemView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for ItemView<'_> {}

// SAFETY:
// - `ItemView` is `Send` because while its alive a `ItemMut` cannot.
// - `ItemView` does not use thread-local data.
unsafe impl ::std::marker::Send for ItemView<'_> {}

impl<'msg> ::protobuf::AsView for ItemView<'msg> {
  type Proxied = Item;
  fn as_view(&self) -> ::protobuf::View<'msg, Item> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for ItemView<'msg> {
  fn into_view<'shorter>(self) -> ItemView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<Item> for ItemView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Item {
    let mut dst = Item::new();
    assert!(unsafe {
      dst.inner.ptr_mut().deep_copy(self.inner.ptr(), dst.inner.arena())
    });
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<Item> for ItemMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Item {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::EntityType for Item {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for ItemView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for ItemMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct ItemMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Item>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for ItemMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for ItemMut<'msg> {
  type Message = Item;
}

impl ::std::fmt::Debug for ItemMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    write!(f, "{}", ::protobuf::__internal::runtime::debug_string(self))
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, Item>> for ItemMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Item>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> ItemMut<'msg> {

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, Item> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> Item {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // name: optional string
  pub fn has_name(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn clear_name(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        0
      );
    }
  }
  pub fn name_opt(&self) -> ::std::option::Option<&'_ ::protobuf::ProtoStr> {
    self.has_name().then(|| self.name())
  }
  pub fn name(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"\"new\"\n").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_name(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

  // kind: optional enum shop.Item.Kind
  pub fn has_kind(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn clear_kind(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        1
      );
    }
  }
  pub fn kind_opt(&self) -> ::std::option::Option<super::shop_item_proto::item::Kind> {
    self.has_kind().then(|| self.kind())
  }
  pub fn kind(&self) -> super::shop_item_proto::item::Kind {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        1, (super::shop_item_proto::item::Kind::Unknown).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_kind(&mut self, val: super::shop_item_proto::item::Kind) {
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

  // picture: optional bytes
  pub fn has_picture(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(2)
    }
  }
  pub fn clear_picture(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        2
      );
    }
  }
  pub fn picture_opt(&self) -> ::std::option::Option<&'_ [u8]> {
    self.has_picture().then(|| self.picture())
  }
  pub fn picture(&self) -> ::protobuf::View<'_, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        2, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }
  pub fn set_picture(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoBytes>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_bytes_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        val);
    }
  }

  // parts: repeated message shop.Item.PartsEntry
  #[inline]
  pub fn parts(&self)
    -> ::protobuf::MapView<'_, ::protobuf::ProtoString, super::shop_item_proto::Item> {
    unsafe {
      <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(&self, ::protobuf::__internal::Private)
        .get_map_at_index(3)
        .map_or_else(
          ::protobuf::__internal::runtime::empty_map::<::protobuf::ProtoString, super::shop_item_proto::Item>,
          |raw| ::protobuf::MapView::from_raw(::protobuf::__internal::Private, raw)
        )
    }
  }
  #[inline]
  pub fn parts_mut(&mut self)
    -> ::protobuf::MapMut<'_, ::protobuf::ProtoString, super::shop_item_proto::Item> {
    unsafe {
      let raw_map = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtrMut>::get_ptr_mut(self, ::protobuf::__internal::Private)
        .get_or_create_mutable_map_at_index(
          3, self.inner.arena()).unwrap();
      let inner = ::protobuf::__internal::runtime::InnerMapMut::new(
        raw_map, self.inner.arena());
      ::protobuf::MapMut::from_inner(::protobuf::__internal::Private, inner)
    }
  }
  #[inline]
  pub fn set_parts(
      &mut self,
      src: impl ::protobuf::IntoProxied<::protobuf::Map<::protobuf::ProtoString, super::shop_item_proto::Item>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_map_field(
        ::protobuf::AsMut::as_mut(self).inner,
        3,
        src);
    }
  }

  // other_kinds: repeated enum shop.Item.Kind
  pub fn other_kinds(&self) -> ::protobuf::RepeatedView<'_, super::shop_item_proto::item::Kind> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        4
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<super::shop_item_proto::item::Kind>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn other_kinds_mut(&mut self) -> ::protobuf::RepeatedMut<'_, super::shop_item_proto::item::Kind> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        4,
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
  pub fn set_other_kinds(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<super::shop_item_proto::item::Kind>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        4,
        src);
    }
  }

  // weight: optional double
  pub fn has_weight(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(5)
    }
  }
  pub fn clear_weight(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        5
      );
    }
  }
  pub fn weight_opt(&self) -> ::std::option::Option<f64> {
    self.has_weight().then(|| self.weight())
  }
  pub fn weight(&self) -> f64 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_f64_at_index(
        5, (f64::INFINITY).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_weight(&mut self, val: f64) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_f64_at_index(
        5, val.into()
      )
    }
  }

  // code: optional int64
  pub fn has_code(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(6)
    }
  }
  pub fn clear_code(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        6
      );
    }
  }
  pub fn code_opt(&self) -> ::std::option::Option<i64> {
    self.has_code().then(|| self.code())
  }
  pub fn code(&self) -> i64 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i64_at_index(
        6, (0i64).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_code(&mut self, val: i64) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_i64_at_index(
        6, val.into()
      )
    }
  }

  // set: optional message shop.Item
  pub fn has_set(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(7)
    }
  }
  pub fn clear_set(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        7
      );
    }
  }
  pub fn set_opt(&self) -> ::std::option::Option<super::shop_item_proto::ItemView<'_>> {
    self.has_set().then(|| self.set())
  }
  pub fn set(&self) -> super::shop_item_proto::ItemView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(7)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::shop_item_proto::ItemView::default())
  }
  pub fn set_mut(&mut self) -> super::shop_item_proto::ItemMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         7, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_set(&mut self,
    val: impl ::protobuf::IntoProxied<super::shop_item_proto::Item>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        7,
        val
      );
    }
  }

  pub fn r#type(&self) -> super::shop_item_proto::item::TypeOneof<'_> {
    match &self.r#type_case() {
      super::shop_item_proto::item::TypeCase::Code =>
          super::shop_item_proto::item::TypeOneof::Code(self.code()),
      super::shop_item_proto::item::TypeCase::Set =>
          super::shop_item_proto::item::TypeOneof::Set(self.set()),
      super::shop_item_proto::item::TypeCase::not_set =>
                super::shop_item_proto::item::TypeOneof::not_set(std::marker::PhantomData)
    }
  }

  pub fn r#type_case(&self) -> super::shop_item_proto::item::TypeCase {
    unsafe {
      let field_num = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(
          &self, ::protobuf::__internal::Private)
          .which_oneof_field_number_by_index(6);
      super::shop_item_proto::item::TypeCase::try_from(field_num).unwrap_unchecked()
    }
  }
}

// SAFETY:
// - `ItemMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for ItemMut<'_> {}

// SAFETY:
// - `ItemMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for ItemMut<'_> {}

impl<'msg> ::protobuf::AsView for ItemMut<'msg> {
  type Proxied = Item;
  fn as_view(&self) -> ::protobuf::View<'_, Item> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for ItemMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, Item>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for ItemMut<'msg> {
  type MutProxied = Item;
  fn as_mut(&mut self) -> ItemMut<'_> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for ItemMut<'msg> {
  fn into_mut<'shorter>(self) -> ItemMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl Item {
  pub fn new() -> Self {
    Self { inner: ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::new() }
  }


  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, Item> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> ItemView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> ItemMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // name: optional string
  pub fn has_name(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(0)
    }
  }
  pub fn clear_name(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        0
      );
    }
  }
  pub fn name_opt(&self) -> ::std::option::Option<&'_ ::protobuf::ProtoStr> {
    self.has_name().then(|| self.name())
  }
  pub fn name(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        0, (b"\"new\"\n").into()
      )
    };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_name(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_string_field(
        ::protobuf::AsMut::as_mut(self).inner,
        0,
        val);
    }
  }

  // kind: optional enum shop.Item.Kind
  pub fn has_kind(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(1)
    }
  }
  pub fn clear_kind(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        1
      );
    }
  }
  pub fn kind_opt(&self) -> ::std::option::Option<super::shop_item_proto::item::Kind> {
    self.has_kind().then(|| self.kind())
  }
  pub fn kind(&self) -> super::shop_item_proto::item::Kind {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i32_at_index(
        1, (super::shop_item_proto::item::Kind::Unknown).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_kind(&mut self, val: super::shop_item_proto::item::Kind) {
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

  // picture: optional bytes
  pub fn has_picture(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(2)
    }
  }
  pub fn clear_picture(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        2
      );
    }
  }
  pub fn picture_opt(&self) -> ::std::option::Option<&'_ [u8]> {
    self.has_picture().then(|| self.picture())
  }
  pub fn picture(&self) -> ::protobuf::View<'_, ::protobuf::ProtoBytes> {
    let str_view = unsafe {
      self.inner.ptr().get_string_at_index(
        2, (b"").into()
      )
    };
    unsafe { str_view.as_ref() }
  }
  pub fn set_picture(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoBytes>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_bytes_field(
        ::protobuf::AsMut::as_mut(self).inner,
        2,
        val);
    }
  }

  // parts: repeated message shop.Item.PartsEntry
  #[inline]
  pub fn parts(&self)
    -> ::protobuf::MapView<'_, ::protobuf::ProtoString, super::shop_item_proto::Item> {
    unsafe {
      <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(&self, ::protobuf::__internal::Private)
        .get_map_at_index(3)
        .map_or_else(
          ::protobuf::__internal::runtime::empty_map::<::protobuf::ProtoString, super::shop_item_proto::Item>,
          |raw| ::protobuf::MapView::from_raw(::protobuf::__internal::Private, raw)
        )
    }
  }
  #[inline]
  pub fn parts_mut(&mut self)
    -> ::protobuf::MapMut<'_, ::protobuf::ProtoString, super::shop_item_proto::Item> {
    unsafe {
      let raw_map = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtrMut>::get_ptr_mut(self, ::protobuf::__internal::Private)
        .get_or_create_mutable_map_at_index(
          3, self.inner.arena()).unwrap();
      let inner = ::protobuf::__internal::runtime::InnerMapMut::new(
        raw_map, self.inner.arena());
      ::protobuf::MapMut::from_inner(::protobuf::__internal::Private, inner)
    }
  }
  #[inline]
  pub fn set_parts(
      &mut self,
      src: impl ::protobuf::IntoProxied<::protobuf::Map<::protobuf::ProtoString, super::shop_item_proto::Item>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_map_field(
        ::protobuf::AsMut::as_mut(self).inner,
        3,
        src);
    }
  }

  // other_kinds: repeated enum shop.Item.Kind
  pub fn other_kinds(&self) -> ::protobuf::RepeatedView<'_, super::shop_item_proto::item::Kind> {
    unsafe {
      self.inner.ptr().get_array_at_index(
        4
      )
    }.map_or_else(
        ::protobuf::__internal::runtime::empty_array::<super::shop_item_proto::item::Kind>,
        |raw| unsafe {
          ::protobuf::RepeatedView::from_raw(::protobuf::__internal::Private, raw)
        }
      )
  }
  pub fn other_kinds_mut(&mut self) -> ::protobuf::RepeatedMut<'_, super::shop_item_proto::item::Kind> {
    unsafe {
      let raw_array = self.inner.ptr_mut().get_or_create_mutable_array_at_index(
        4,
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
  pub fn set_other_kinds(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<super::shop_item_proto::item::Kind>>) {
    unsafe {
      ::protobuf::__internal::runtime::message_set_repeated_field(
        ::protobuf::AsMut::as_mut(self).inner,
        4,
        src);
    }
  }

  // weight: optional double
  pub fn has_weight(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(5)
    }
  }
  pub fn clear_weight(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        5
      );
    }
  }
  pub fn weight_opt(&self) -> ::std::option::Option<f64> {
    self.has_weight().then(|| self.weight())
  }
  pub fn weight(&self) -> f64 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_f64_at_index(
        5, (f64::INFINITY).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_weight(&mut self, val: f64) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_f64_at_index(
        5, val.into()
      )
    }
  }

  // code: optional int64
  pub fn has_code(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(6)
    }
  }
  pub fn clear_code(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        6
      );
    }
  }
  pub fn code_opt(&self) -> ::std::option::Option<i64> {
    self.has_code().then(|| self.code())
  }
  pub fn code(&self) -> i64 {
    unsafe {
      // TODO: b/361751487: This .into() and .try_into() is only
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      // perfectly (and do an unchecked conversion for
      // i32->enum types, since even for closed enums we trust
      // upb to only return one of the named values).
      self.inner.ptr().get_i64_at_index(
        6, (0i64).into()
      ).try_into().unwrap()
    }
  }
  pub fn set_code(&mut self, val: i64) {
    unsafe {
      // TODO: b/361751487: This .into() is only here
      // here for the enum<->i32 case, we should avoid it for
      // other primitives where the types naturally match
      //perfectly.
      self.inner.ptr_mut().set_base_field_i64_at_index(
        6, val.into()
      )
    }
  }

  // set: optional message shop.Item
  pub fn has_set(&self) -> bool {
    unsafe {
      self.inner.ptr().has_field_at_index(7)
    }
  }
  pub fn clear_set(&mut self) {
    unsafe {
      self.inner.ptr().clear_field_at_index(
        7
      );
    }
  }
  pub fn set_opt(&self) -> ::std::option::Option<super::shop_item_proto::ItemView<'_>> {
    self.has_set().then(|| self.set())
  }
  pub fn set(&self) -> super::shop_item_proto::ItemView<'_> {
    let submsg = unsafe {
      self.inner.ptr().get_message_at_index(7)
    };
    submsg
        .map(|ptr| unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap(ptr).into() })
       .unwrap_or(super::shop_item_proto::ItemView::default())
  }
  pub fn set_mut(&mut self) -> super::shop_item_proto::ItemMut<'_> {
     let ptr = unsafe {
       self.inner.ptr_mut().get_or_create_mutable_message_at_index(
         7, self.inner.arena()
       ).unwrap()
     };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         ptr
     ).into()
  }
  pub fn set_set(&mut self,
    val: impl ::protobuf::IntoProxied<super::shop_item_proto::Item>) {

    unsafe {
      ::protobuf::__internal::runtime::message_set_sub_message(
        ::protobuf::AsMut::as_mut(self).inner,
        7,
        val
      );
    }
  }

  pub fn r#type(&self) -> super::shop_item_proto::item::TypeOneof<'_> {
    match &self.r#type_case() {
      super::shop_item_proto::item::TypeCase::Code =>
          super::shop_item_proto::item::TypeOneof::Code(self.code()),
      super::shop_item_proto::item::TypeCase::Set =>
          super::shop_item_proto::item::TypeOneof::Set(self.set()),
      super::shop_item_proto::item::TypeCase::not_set =>
                super::shop_item_proto::item::TypeOneof::not_set(std::marker::PhantomData)
    }
  }

  pub fn r#type_case(&self) -> super::shop_item_proto::item::TypeCase {
    unsafe {
      let field_num = <Self as ::protobuf::__internal::runtime::UpbGetMessagePtr>::get_ptr(
          &self, ::protobuf::__internal::Private)
          .which_oneof_field_number_by_index(6);
      super::shop_item_proto::item::TypeCase::try_from(field_num).unwrap_unchecked()
    }
  }
}  // impl Item

impl ::std::ops::Drop for Item {
  #[inline]
  fn drop(&mut self) {
  }
}

impl ::std::clone::Clone for Item {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for Item {
  type Proxied = Self;
  fn as_view(&self) -> ItemView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for Item {
  type MutProxied = Self;
  fn as_mut(&mut self) -> ItemMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for Item {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        super::shop_item_proto::shop__Item_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("$N1T40GH +3^)|*");
        super::shop_item_proto::item::shop__Item__PartsEntry_msg_init.0 =
            ::protobuf::__internal::runtime::build_mini_table("%1T3");
        ::protobuf::__internal::runtime::link_mini_table(
            super::shop_item_proto::shop__Item_msg_init.0, &[super::shop_item_proto::item::shop__Item__PartsEntry_msg_init.0,
            super::shop_item_proto::shop__Item_msg_init.0,
            ], &[<super::shop_item_proto::item::Kind as ::protobuf::__internal::runtime::AssociatedMiniTableEnum>::mini_table(),
            <super::shop_item_proto::item::Kind as ::protobuf::__internal::runtime::AssociatedMiniTableEnum>::mini_table(),
            ]);
        ::protobuf::__internal::runtime::link_mini_table(
            super::shop_item_proto::item::shop__Item__PartsEntry_msg_init.0, &[super::shop_item_proto::shop__Item_msg_init.0,
            ], &[]);
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::shop_item_proto::shop__Item_msg_init.0)
      }).0
    }
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbWithReflection for Item {
  const FULL_NAME: &'static str = "shop.Item";
  fn def_init() -> ::protobuf::__internal::runtime::DefPoolInit {
    super::shop_item_proto::shop_item_proto_def_init(::protobuf::__internal::Private)
  }
  fn message_def_cached() -> &'static ::protobuf::__internal::runtime::MessageDefCached {
    static CACHED: ::protobuf::__internal::runtime::MessageDefCached =
        ::protobuf::__internal::runtime::MessageDefCached::new();
    &CACHED
  }
}
impl ::protobuf::WithReflection for Item {}
unsafe impl ::protobuf::__internal::runtime::UpbGetArena for Item {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for Item {
  type Msg = Item;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Item> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for Item {
  type Msg = Item;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Item> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtrMut for ItemMut<'_> {
  type Msg = Item;
  fn get_ptr_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Item> {
    self.inner.ptr_mut()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for ItemMut<'_> {
  type Msg = Item;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Item> {
    self.inner.ptr()
  }
}
unsafe impl ::protobuf::__internal::runtime::UpbGetMessagePtr for ItemView<'_> {
  type Msg = Item;
  fn get_ptr(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessagePtr<Item> {
    self.inner.ptr()
  }
}

unsafe impl ::protobuf::__internal::runtime::UpbGetArena for ItemMut<'_> {
  fn get_arena(&mut self, _private: ::protobuf::__internal::Private) -> &::protobuf::__internal::runtime::Arena {
    self.inner.arena()
  }
}

pub mod item {// This variable must not be referenced except by protobuf generated
// code.
pub(crate) static mut shop__Item__PartsEntry_msg_init: ::protobuf::__internal::runtime::MiniTableInitPtr =
    ::protobuf::__internal::runtime::MiniTableInitPtr(::protobuf::__internal::runtime::MiniTablePtr::dangling());
#[allow(dead_code)]
pub(crate) struct PartsEntry;

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTable for PartsEntry {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTablePtr {
    static ONCE_LOCK: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableInitPtr> =
        ::std::sync::OnceLock::new();
    unsafe {
      ONCE_LOCK.get_or_init(|| {
        <super::super::shop_item_proto::Item as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table();
        ::protobuf::__internal::runtime::MiniTableInitPtr(super::super::shop_item_proto::item::shop__Item__PartsEntry_msg_init.0)
      }).0
    }
  }
}
#[repr(transparent)]
#[derive(Clone, Copy, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct Kind(i32);

#[allow(non_upper_case_globals)]
impl Kind {
  pub const Unknown: Kind = Kind(0);
  pub const Toy: Kind = Kind(1);
  pub const Game: Kind = Kind(1);
  pub const _2D: Kind = Kind(-2);

  fn constant_name(&self) -> ::std::option::Option<&'static str> {
    #[allow(unreachable_patterns)] // In the case of aliases, just emit them all and let the first one match.
    Some(match self.0 {
      0 => "Unknown",
      1 => "Toy",
      -2 => "_2D",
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

impl ::std::convert::From<Kind> for i32 {
  fn from(val: Kind) -> i32 {
    val.0
  }
}

impl ::std::convert::TryFrom<i32> for Kind {
  type Error = ::protobuf::UnknownEnumValue<Self>;

  fn try_from(val: i32) -> ::std::result::Result<Kind, Self::Error> {
    if <Self as ::protobuf::__internal::Enum>::is_known(val) {
      Ok(Self(val))
    } else {
      Err(::protobuf::UnknownEnumValue::new(::protobuf::__internal::Private, val))
    }
  }
}

impl ::std::default::Default for Kind {
  fn default() -> Self {
    Self(0)
  }
}

impl ::std::fmt::Debug for Kind {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    if let Some(constant_name) = self.constant_name() {
      write!(f, "Kind::{}", constant_name)
    } else {
      write!(f, "Kind::from({})", self.0)
    }
  }
}

impl ::protobuf::IntoProxied<i32> for Kind {
  fn into_proxied(self, _: ::protobuf::__internal::Private) -> i32 {
    self.0
  }
}

impl ::protobuf::__internal::SealedInternal for Kind {}

impl ::protobuf::Proxied for Kind {
  type View<'a> = Kind;
}

impl ::protobuf::AsView for Kind {
  type Proxied = Kind;

  fn as_view(&self) -> Kind {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for Kind {
  fn into_view<'shorter>(self) -> Kind where 'msg: 'shorter {
    self
  }
}

// SAFETY: this is an enum type
unsafe impl ::protobuf::__internal::Enum for Kind {
  const NAME: &'static str = "Kind";

  fn is_known(value: i32) -> bool {
    matches!(value, 0|1|-2)
  }
}

impl ::protobuf::__internal::EntityType for Kind {
    type Tag = ::protobuf::__internal::entity_tag::EnumTag;
}

unsafe impl ::protobuf::__internal::runtime::AssociatedMiniTableEnum for Kind {
  fn mini_table() -> ::protobuf::__internal::runtime::MiniTableEnumPtr {
    static MINI_TABLE: ::std::sync::OnceLock<::protobuf::__internal::runtime::MiniTableEnumInitPtr> =
        ::std::sync::OnceLock::new();
    MINI_TABLE.get_or_init(|| unsafe {
      ::protobuf::__internal::runtime::MiniTableEnumInitPtr(
          ::protobuf::__internal::runtime::build_enum_mini_table("!$x~~~~~b!"))
    }).0
  }
}

#[non_exhaustive]
#[derive(Debug, Clone, Copy)]
#[allow(dead_code)]
#[repr(u32)]
pub enum TypeOneof<'msg> {
  Code(i64) = 7,
  Set(::protobuf::View<'msg, super::super::shop_item_proto::Item>) = 8,

  not_set(std::marker::PhantomData<&'msg ()>) = 0
}
#[repr(C)]
#[derive(Debug, Copy, Clone, PartialEq, Eq)]
#[non_exhaustive]
#[allow(dead_code)]
pub enum TypeCase {
  Code = 7,
  Set = 8,

  not_set = 0
}

impl TypeCase {
  #[allow(dead_code)]
  pub(crate) fn try_from(v: u32) -> ::std::option::Option<TypeCase> {
    match v {
      0 => Some(TypeCase::not_set),
      7 => Some(TypeCase::Code),
      8 => Some(TypeCase::Set),
      _ => None
    }
  }
}
}  // pub mod item


#[doc(hidden)]
pub fn shop_item_proto_def_init(_private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::DefPoolInit {
  static INIT: ::std::sync::OnceLock<::protobuf::__internal::runtime::DefPoolInit> =
      ::std::sync::OnceLock::new();
  *INIT.get_or_init(|| {
    // SAFETY: This is the file's own name and descriptor, the inits of
    // the files it imports, and its own MiniTables in upb's layout order.
    unsafe {
      ::protobuf::__internal::runtime::build_def_init(
        c"shop/item.proto",
        super::__unstable::SHOP_ITEM_DESCRIPTOR_INFO.descriptor,
        &[
        ],
        &[
          <super::shop_item_proto::Item as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
          <super::shop_item_proto::item::PartsEntry as ::protobuf::__internal::runtime::AssociatedMiniTable>::mini_table(),
        ],
        &[
          <super::shop_item_proto::item::Kind as ::protobuf::__internal::runtime::AssociatedMiniTableEnum>::mini_table(),
        ],
        &[
        ],
      )
    }
  })
}
