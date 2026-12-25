const _: () = ::protobuf::__internal::assert_compatible_gencode_version("0.37.1-release");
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
    ::protobuf::__internal::runtime::debug_string(self.raw_msg(), f)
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
    ::protobuf::__internal::runtime::debug_string(self.raw_msg(), f)
  }
}

impl ::std::default::Default for ItemView<'_> {
  fn default() -> ItemView<'static> {
    unsafe {
      ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(proto2_rust_thunk_Message_shop_Item_default_instance())
    }
    .into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, Item>> for ItemView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Item>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> ItemView<'msg> {
  fn raw_msg(&self) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }

  pub fn to_owned(&self) -> Item {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // name: optional string
  pub fn has_name(self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_name_has(self.raw_msg())
    }
  }
  pub fn name_opt(self) -> ::std::option::Option<&'msg ::protobuf::ProtoStr> {
    self.has_name().then(|| self.name())
  }
  pub fn name(self) -> ::protobuf::View<'msg, ::protobuf::ProtoString> {
    let str_view = unsafe { proto2_rust_thunk_shop_Item_name_get(self.raw_msg()) };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }

  // kind: optional enum shop.Item.Kind
  pub fn has_kind(self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_kind_has(self.raw_msg())
    }
  }
  pub fn kind_opt(self) -> ::std::option::Option<super::shop_item_proto::item::Kind> {
    self.has_kind().then(|| self.kind())
  }
  pub fn kind(self) -> super::shop_item_proto::item::Kind {
    unsafe { proto2_rust_thunk_shop_Item_kind_get(self.raw_msg()) }
  }

  // picture: optional bytes
  pub fn has_picture(self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_picture_has(self.raw_msg())
    }
  }
  pub fn picture(self) -> ::protobuf::ProtoBytesCow<'msg> {
    let cord_is_flat = unsafe { proto2_rust_thunk_shop_Item_picture_cord_is_flat(self.raw_msg()) };
    if cord_is_flat {
      let view = unsafe { proto2_rust_thunk_shop_Item_picture_get_cord_borrowed(self.raw_msg()) };
      return ::protobuf::ProtoBytesCow::Borrowed(
        unsafe { view.as_ref() }
      )
    }

    let owned = unsafe { proto2_rust_thunk_shop_Item_picture_get_cord_owned(self.raw_msg()) };
    let inner = unsafe { ::protobuf::__internal::runtime::InnerProtoString::from_raw(owned) };

    ::protobuf::ProtoBytesCow::Owned(
      ::protobuf::ProtoBytes::from_inner(::protobuf::__internal::Private, inner)
    )
  }

  // parts: repeated message shop.Item.PartsEntry
  #[inline]
  pub fn parts(self)
    -> ::protobuf::MapView<'msg, ::protobuf::ProtoString, super::shop_item_proto::Item> {
    unsafe {
      ::protobuf::MapView::from_raw(::protobuf::__internal::Private,
        proto2_rust_thunk_shop_Item_parts_get(self.raw_msg()))
    }
  }

  // other_kinds: repeated enum shop.Item.Kind
  pub fn other_kinds(self) -> ::protobuf::RepeatedView<'msg, super::shop_item_proto::item::Kind> {
    unsafe {
      ::protobuf::RepeatedView::from_raw(
        ::protobuf::__internal::Private,
        proto2_rust_thunk_shop_Item_other_kinds_get(self.raw_msg()),
      )
    }
  }

  // weight: optional double
  pub fn has_weight(self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_weight_has(self.raw_msg())
    }
  }
  pub fn weight_opt(self) -> ::std::option::Option<f64> {
    self.has_weight().then(|| self.weight())
  }
  pub fn weight(self) -> f64 {
    unsafe { proto2_rust_thunk_shop_Item_weight_get(self.raw_msg()) }
  }

  // code: optional int64
  pub fn has_code(self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_code_has(self.raw_msg())
    }
  }
  pub fn code_opt(self) -> ::std::option::Option<i64> {
    self.has_code().then(|| self.code())
  }
  pub fn code(self) -> i64 {
    unsafe { proto2_rust_thunk_shop_Item_code_get(self.raw_msg()) }
  }

  // set: optional message shop.Item
  pub fn has_set(self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_set_has(self.raw_msg())
    }
  }
  pub fn set_opt(self) -> ::std::option::Option<super::shop_item_proto::ItemView<'msg>> {
    self.has_set().then(|| self.set())
  }
  pub fn set(self) -> super::shop_item_proto::ItemView<'msg> {
    let submsg = unsafe { proto2_rust_thunk_shop_Item_set_get(self.raw_msg()) };
    let inner = unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(submsg) };
    inner.into()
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
    unsafe { proto2_rust_thunk_shop_Item_type_case(self.raw_msg()) }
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
    let dst = Item::new();
    unsafe { ::protobuf::__internal::runtime::proto2_rust_Message_copy_from(dst.inner.raw(), self.inner.raw()) };
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<Item> for ItemMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Item {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::runtime::CppMapTypeConversions for Item {
    fn get_prototype() -> ::protobuf::__internal::runtime::FfiMapValue {
        ::protobuf::__internal::runtime::FfiMapValue::make_message(<ItemView as ::std::default::Default>::default().raw_msg())
    }

    fn to_map_value(self) -> ::protobuf::__internal::runtime::FfiMapValue {
        ::protobuf::__internal::runtime::FfiMapValue::make_message(std::mem::ManuallyDrop::new(self).raw_msg())
    }

    unsafe fn from_map_value<'b>(value: ::protobuf::__internal::runtime::FfiMapValue) -> ItemView<'b> {
        debug_assert_eq!(value.tag, ::protobuf::__internal::runtime::FfiMapValueTag::Message);
        unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(value.val.m).into() }
    }

    unsafe fn mut_from_map_value<'b>(value: ::protobuf::__internal::runtime::FfiMapValue) -> ItemMut<'b> {
        debug_assert_eq!(value.tag, ::protobuf::__internal::runtime::FfiMapValueTag::Message);
        let inner = unsafe { ::protobuf::__internal::runtime::MessageMutInner::wrap_raw(value.val.m) };
        ItemMut { inner }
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
    ::protobuf::__internal::runtime::debug_string(self.raw_msg(), f)
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, Item>> for ItemMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Item>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> ItemMut<'msg> {
  fn raw_msg(&self) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }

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
      proto2_rust_thunk_shop_Item_name_has(self.raw_msg())
    }
  }
  pub fn clear_name(&mut self) {
    unsafe { proto2_rust_thunk_shop_Item_name_clear(self.raw_msg()) }
  }
  pub fn name_opt(&self) -> ::std::option::Option<&'_ ::protobuf::ProtoStr> {
    self.has_name().then(|| self.name())
  }
  pub fn name(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe { proto2_rust_thunk_shop_Item_name_get(self.raw_msg()) };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_name(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    let s = val.into_proxied(::protobuf::__internal::Private);
    unsafe {
      proto2_rust_thunk_shop_Item_name_set(
        self.inner.raw(),
        s.into_inner(::protobuf::__internal::Private).into_raw()
      );
    }
  }

  // kind: optional enum shop.Item.Kind
  pub fn has_kind(&self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_kind_has(self.raw_msg())
    }
  }
  pub fn clear_kind(&mut self) {
    unsafe { proto2_rust_thunk_shop_Item_kind_clear(self.raw_msg()) }
  }
  pub fn kind_opt(&self) -> ::std::option::Option<super::shop_item_proto::item::Kind> {
    self.has_kind().then(|| self.kind())
  }
  pub fn kind(&self) -> super::shop_item_proto::item::Kind {
    unsafe { proto2_rust_thunk_shop_Item_kind_get(self.raw_msg()) }
  }
  pub fn set_kind(&mut self, val: super::shop_item_proto::item::Kind) {
    unsafe { proto2_rust_thunk_shop_Item_kind_set(self.raw_msg(), val) }
  }

  // picture: optional bytes
  pub fn has_picture(&self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_picture_has(self.raw_msg())
    }
  }
  pub fn clear_picture(&mut self) {
    unsafe { proto2_rust_thunk_shop_Item_picture_clear(self.raw_msg()) }
  }
  pub fn picture(&self) -> ::protobuf::ProtoBytesCow<'_> {
    let cord_is_flat = unsafe { proto2_rust_thunk_shop_Item_picture_cord_is_flat(self.raw_msg()) };
    if cord_is_flat {
      let view = unsafe { proto2_rust_thunk_shop_Item_picture_get_cord_borrowed(self.raw_msg()) };
      return ::protobuf::ProtoBytesCow::Borrowed(
        unsafe { view.as_ref() }
      )
    }

    let owned = unsafe { proto2_rust_thunk_shop_Item_picture_get_cord_owned(self.raw_msg()) };
    let inner = unsafe { ::protobuf::__internal::runtime::InnerProtoString::from_raw(owned) };

    ::protobuf::ProtoBytesCow::Owned(
      ::protobuf::ProtoBytes::from_inner(::protobuf::__internal::Private, inner)
    )
  }
  pub fn set_picture(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoBytes>) {
    let s = val.into_proxied(::protobuf::__internal::Private);
    unsafe {
      proto2_rust_thunk_shop_Item_picture_set(
        self.inner.raw(),
        s.into_inner(::protobuf::__internal::Private).into_raw()
      );
    }
  }

  // parts: repeated message shop.Item.PartsEntry
  #[inline]
  pub fn parts(&self)
    -> ::protobuf::MapView<'_, ::protobuf::ProtoString, super::shop_item_proto::Item> {
    unsafe {
      ::protobuf::MapView::from_raw(::protobuf::__internal::Private,
        proto2_rust_thunk_shop_Item_parts_get(self.raw_msg()))
    }
  }
  #[inline]
  pub fn parts_mut(&mut self)
    -> ::protobuf::MapMut<'_, ::protobuf::ProtoString, super::shop_item_proto::Item> {
    let inner = ::protobuf::__internal::runtime::InnerMapMut::new(
      unsafe { proto2_rust_thunk_shop_Item_parts_get_mut(self.raw_msg()) });
    unsafe { ::protobuf::MapMut::from_inner(::protobuf::__internal::Private, inner) }
  }
  #[inline]
  pub fn set_parts(
      &mut self,
      src: impl ::protobuf::IntoProxied<::protobuf::Map<::protobuf::ProtoString, super::shop_item_proto::Item>>) {
    let val = ::std::mem::ManuallyDrop::new(
        src.into_proxied(::protobuf::__internal::Private));
    unsafe {
      proto2_rust_thunk_shop_Item_parts_set(
          self.raw_msg(),
          val.as_raw(::protobuf::__internal::Private));
    }
  }

  // other_kinds: repeated enum shop.Item.Kind
  pub fn other_kinds(&self) -> ::protobuf::RepeatedView<'_, super::shop_item_proto::item::Kind> {
    unsafe {
      ::protobuf::RepeatedView::from_raw(
        ::protobuf::__internal::Private,
        proto2_rust_thunk_shop_Item_other_kinds_get(self.raw_msg()),
      )
    }
  }
  pub fn other_kinds_mut(&mut self) -> ::protobuf::RepeatedMut<'_, super::shop_item_proto::item::Kind> {
    unsafe {
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          proto2_rust_thunk_shop_Item_other_kinds_get_mut(self.raw_msg()),
        ),
      )
    }
  }
  pub fn set_other_kinds(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<super::shop_item_proto::item::Kind>>) {
    // Prevent the memory from being deallocated. The setter
    // transfers ownership of the memory to the parent message.
    let val = std::mem::ManuallyDrop::new(src.into_proxied(::protobuf::__internal::Private));
    unsafe {
      proto2_rust_thunk_shop_Item_other_kinds_move_set(self.raw_msg(),
        val.inner(::protobuf::__internal::Private).raw());
    }
  }

  // weight: optional double
  pub fn has_weight(&self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_weight_has(self.raw_msg())
    }
  }
  pub fn clear_weight(&mut self) {
    unsafe { proto2_rust_thunk_shop_Item_weight_clear(self.raw_msg()) }
  }
  pub fn weight_opt(&self) -> ::std::option::Option<f64> {
    self.has_weight().then(|| self.weight())
  }
  pub fn weight(&self) -> f64 {
    unsafe { proto2_rust_thunk_shop_Item_weight_get(self.raw_msg()) }
  }
  pub fn set_weight(&mut self, val: f64) {
    unsafe { proto2_rust_thunk_shop_Item_weight_set(self.raw_msg(), val) }
  }

  // code: optional int64
  pub fn has_code(&self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_code_has(self.raw_msg())
    }
  }
  pub fn clear_code(&mut self) {
    unsafe { proto2_rust_thunk_shop_Item_code_clear(self.raw_msg()) }
  }
  pub fn code_opt(&self) -> ::std::option::Option<i64> {
    self.has_code().then(|| self.code())
  }
  pub fn code(&self) -> i64 {
    unsafe { proto2_rust_thunk_shop_Item_code_get(self.raw_msg()) }
  }
  pub fn set_code(&mut self, val: i64) {
    unsafe { proto2_rust_thunk_shop_Item_code_set(self.raw_msg(), val) }
  }

  // set: optional message shop.Item
  pub fn has_set(&self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_set_has(self.raw_msg())
    }
  }
  pub fn clear_set(&mut self) {
    unsafe { proto2_rust_thunk_shop_Item_set_clear(self.raw_msg()) }
  }
  pub fn set_opt(&self) -> ::std::option::Option<super::shop_item_proto::ItemView<'_>> {
    self.has_set().then(|| self.set())
  }
  pub fn set(&self) -> super::shop_item_proto::ItemView<'_> {
    let submsg = unsafe { proto2_rust_thunk_shop_Item_set_get(self.raw_msg()) };
    let inner = unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(submsg) };
    inner.into()
  }
  pub fn set_mut(&mut self) -> super::shop_item_proto::ItemMut<'_> {
     let raw_msg = unsafe { proto2_rust_thunk_shop_Item_set_get_mut(self.raw_msg()) };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         raw_msg
     ).into()
  }
  pub fn set_set(&mut self,
    val: impl ::protobuf::IntoProxied<super::shop_item_proto::Item>) {

    let mut val = val.into_proxied(::protobuf::__internal::Private);
    unsafe {
      proto2_rust_thunk_shop_Item_set_set(
        self.inner.raw(),
        ::protobuf::__internal::runtime::CppGetRawMessageMut::get_raw_message_mut(&mut val, ::protobuf::__internal::Private));
    }
    // Prevent the memory from being deallocated. The setter
    // transfers ownership of the memory to the parent message.
    let _ = std::mem::ManuallyDrop::new(val);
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
    unsafe { proto2_rust_thunk_shop_Item_type_case(self.raw_msg()) }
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
    let raw = unsafe { proto2_rust_thunk_Message_shop_Item_new() };
    let inner = unsafe { ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::wrap_raw(raw) };
    Self { inner }
  }

  fn raw_msg(&self) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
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
      proto2_rust_thunk_shop_Item_name_has(self.raw_msg())
    }
  }
  pub fn clear_name(&mut self) {
    unsafe { proto2_rust_thunk_shop_Item_name_clear(self.raw_msg()) }
  }
  pub fn name_opt(&self) -> ::std::option::Option<&'_ ::protobuf::ProtoStr> {
    self.has_name().then(|| self.name())
  }
  pub fn name(&self) -> ::protobuf::View<'_, ::protobuf::ProtoString> {
    let str_view = unsafe { proto2_rust_thunk_shop_Item_name_get(self.raw_msg()) };
    ::protobuf::ProtoStr::from_utf8_unchecked(unsafe { str_view.as_ref() })
  }
  pub fn set_name(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoString>) {
    let s = val.into_proxied(::protobuf::__internal::Private);
    unsafe {
      proto2_rust_thunk_shop_Item_name_set(
        self.inner.raw(),
        s.into_inner(::protobuf::__internal::Private).into_raw()
      );
    }
  }

  // kind: optional enum shop.Item.Kind
  pub fn has_kind(&self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_kind_has(self.raw_msg())
    }
  }
  pub fn clear_kind(&mut self) {
    unsafe { proto2_rust_thunk_shop_Item_kind_clear(self.raw_msg()) }
  }
  pub fn kind_opt(&self) -> ::std::option::Option<super::shop_item_proto::item::Kind> {
    self.has_kind().then(|| self.kind())
  }
  pub fn kind(&self) -> super::shop_item_proto::item::Kind {
    unsafe { proto2_rust_thunk_shop_Item_kind_get(self.raw_msg()) }
  }
  pub fn set_kind(&mut self, val: super::shop_item_proto::item::Kind) {
    unsafe { proto2_rust_thunk_shop_Item_kind_set(self.raw_msg(), val) }
  }

  // picture: optional bytes
  pub fn has_picture(&self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_picture_has(self.raw_msg())
    }
  }
  pub fn clear_picture(&mut self) {
    unsafe { proto2_rust_thunk_shop_Item_picture_clear(self.raw_msg()) }
  }
  pub fn picture(&self) -> ::protobuf::ProtoBytesCow<'_> {
    let cord_is_flat = unsafe { proto2_rust_thunk_shop_Item_picture_cord_is_flat(self.raw_msg()) };
    if cord_is_flat {
      let view = unsafe { proto2_rust_thunk_shop_Item_picture_get_cord_borrowed(self.raw_msg()) };
      return ::protobuf::ProtoBytesCow::Borrowed(
        unsafe { view.as_ref() }
      )
    }

    let owned = unsafe { proto2_rust_thunk_shop_Item_picture_get_cord_owned(self.raw_msg()) };
    let inner = unsafe { ::protobuf::__internal::runtime::InnerProtoString::from_raw(owned) };

    ::protobuf::ProtoBytesCow::Owned(
      ::protobuf::ProtoBytes::from_inner(::protobuf::__internal::Private, inner)
    )
  }
  pub fn set_picture(&mut self, val: impl ::protobuf::IntoProxied<::protobuf::ProtoBytes>) {
    let s = val.into_proxied(::protobuf::__internal::Private);
    unsafe {
      proto2_rust_thunk_shop_Item_picture_set(
        self.inner.raw(),
        s.into_inner(::protobuf::__internal::Private).into_raw()
      );
    }
  }

  // parts: repeated message shop.Item.PartsEntry
  #[inline]
  pub fn parts(&self)
    -> ::protobuf::MapView<'_, ::protobuf::ProtoString, super::shop_item_proto::Item> {
    unsafe {
      ::protobuf::MapView::from_raw(::protobuf::__internal::Private,
        proto2_rust_thunk_shop_Item_parts_get(self.raw_msg()))
    }
  }
  #[inline]
  pub fn parts_mut(&mut self)
    -> ::protobuf::MapMut<'_, ::protobuf::ProtoString, super::shop_item_proto::Item> {
    let inner = ::protobuf::__internal::runtime::InnerMapMut::new(
      unsafe { proto2_rust_thunk_shop_Item_parts_get_mut(self.raw_msg()) });
    unsafe { ::protobuf::MapMut::from_inner(::protobuf::__internal::Private, inner) }
  }
  #[inline]
  pub fn set_parts(
      &mut self,
      src: impl ::protobuf::IntoProxied<::protobuf::Map<::protobuf::ProtoString, super::shop_item_proto::Item>>) {
    let val = ::std::mem::ManuallyDrop::new(
        src.into_proxied(::protobuf::__internal::Private));
    unsafe {
      proto2_rust_thunk_shop_Item_parts_set(
          self.raw_msg(),
          val.as_raw(::protobuf::__internal::Private));
    }
  }

  // other_kinds: repeated enum shop.Item.Kind
  pub fn other_kinds(&self) -> ::protobuf::RepeatedView<'_, super::shop_item_proto::item::Kind> {
    unsafe {
      ::protobuf::RepeatedView::from_raw(
        ::protobuf::__internal::Private,
        proto2_rust_thunk_shop_Item_other_kinds_get(self.raw_msg()),
      )
    }
  }
  pub fn other_kinds_mut(&mut self) -> ::protobuf::RepeatedMut<'_, super::shop_item_proto::item::Kind> {
    unsafe {
      ::protobuf::RepeatedMut::from_inner(
        ::protobuf::__internal::Private,
        ::protobuf::__internal::runtime::InnerRepeatedMut::new(
          proto2_rust_thunk_shop_Item_other_kinds_get_mut(self.raw_msg()),
        ),
      )
    }
  }
  pub fn set_other_kinds(&mut self, src: impl ::protobuf::IntoProxied<::protobuf::Repeated<super::shop_item_proto::item::Kind>>) {
    // Prevent the memory from being deallocated. The setter
    // transfers ownership of the memory to the parent message.
    let val = std::mem::ManuallyDrop::new(src.into_proxied(::protobuf::__internal::Private));
    unsafe {
      proto2_rust_thunk_shop_Item_other_kinds_move_set(self.raw_msg(),
        val.inner(::protobuf::__internal::Private).raw());
    }
  }

  // weight: optional double
  pub fn has_weight(&self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_weight_has(self.raw_msg())
    }
  }
  pub fn clear_weight(&mut self) {
    unsafe { proto2_rust_thunk_shop_Item_weight_clear(self.raw_msg()) }
  }
  pub fn weight_opt(&self) -> ::std::option::Option<f64> {
    self.has_weight().then(|| self.weight())
  }
  pub fn weight(&self) -> f64 {
    unsafe { proto2_rust_thunk_shop_Item_weight_get(self.raw_msg()) }
  }
  pub fn set_weight(&mut self, val: f64) {
    unsafe { proto2_rust_thunk_shop_Item_weight_set(self.raw_msg(), val) }
  }

  // code: optional int64
  pub fn has_code(&self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_code_has(self.raw_msg())
    }
  }
  pub fn clear_code(&mut self) {
    unsafe { proto2_rust_thunk_shop_Item_code_clear(self.raw_msg()) }
  }
  pub fn code_opt(&self) -> ::std::option::Option<i64> {
    self.has_code().then(|| self.code())
  }
  pub fn code(&self) -> i64 {
    unsafe { proto2_rust_thunk_shop_Item_code_get(self.raw_msg()) }
  }
  pub fn set_code(&mut self, val: i64) {
    unsafe { proto2_rust_thunk_shop_Item_code_set(self.raw_msg(), val) }
  }

  // set: optional message shop.Item
  pub fn has_set(&self) -> bool {
    unsafe {
      proto2_rust_thunk_shop_Item_set_has(self.raw_msg())
    }
  }
  pub fn clear_set(&mut self) {
    unsafe { proto2_rust_thunk_shop_Item_set_clear(self.raw_msg()) }
  }
  pub fn set_opt(&self) -> ::std::option::Option<super::shop_item_proto::ItemView<'_>> {
    self.has_set().then(|| self.set())
  }
  pub fn set(&self) -> super::shop_item_proto::ItemView<'_> {
    let submsg = unsafe { proto2_rust_thunk_shop_Item_set_get(self.raw_msg()) };
    let inner = unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(submsg) };
    inner.into()
  }
  pub fn set_mut(&mut self) -> super::shop_item_proto::ItemMut<'_> {
     let raw_msg = unsafe { proto2_rust_thunk_shop_Item_set_get_mut(self.raw_msg()) };
     ::protobuf::__internal::runtime::MessageMutInner::from_parent(
         self.as_message_mut_inner(::protobuf::__internal::Private),
         raw_msg
     ).into()
  }
  pub fn set_set(&mut self,
    val: impl ::protobuf::IntoProxied<super::shop_item_proto::Item>) {

    let mut val = val.into_proxied(::protobuf::__internal::Private);
    unsafe {
      proto2_rust_thunk_shop_Item_set_set(
        self.inner.raw(),
        ::protobuf::__internal::runtime::CppGetRawMessageMut::get_raw_message_mut(&mut val, ::protobuf::__internal::Private));
    }
    // Prevent the memory from being deallocated. The setter
    // transfers ownership of the memory to the parent message.
    let _ = std::mem::ManuallyDrop::new(val);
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
    unsafe { proto2_rust_thunk_shop_Item_type_case(self.raw_msg()) }
  }
}  // impl Item

impl ::std::ops::Drop for Item {
  #[inline]
  fn drop(&mut self) {
    unsafe { ::protobuf::__internal::runtime::proto2_rust_Message_delete(self.raw_msg()); }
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

unsafe impl ::protobuf::__internal::runtime::CppGetRawMessageMut for ItemMut<'_> {
  fn get_raw_message_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }
}

unsafe impl ::protobuf::__internal::runtime::CppGetRawMessage for ItemView<'_> {
  fn get_raw_message(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }
}

pub mod item {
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

impl ::protobuf::__internal::runtime::CppMapTypeConversions for Kind {
    fn get_prototype() -> ::protobuf::__internal::runtime::FfiMapValue {
        Self::to_map_value(Self::default())
    }

    fn to_map_value(self) -> ::protobuf::__internal::runtime::FfiMapValue {
        ::protobuf::__internal::runtime::FfiMapValue::make_u32(self.0 as u32)
    }

    unsafe fn from_map_value<'a>(value: ::protobuf::__internal::runtime::FfiMapValue) -> ::protobuf::View<'a, Self> {
        debug_assert_eq!(value.tag, ::protobuf::__internal::runtime::FfiMapValueTag::U32);
        Kind(unsafe { value.val.u as i32 })
    }
}
impl ::protobuf::__internal::EntityType for Kind {
    type Tag = ::protobuf::__internal::entity_tag::EnumTag;
}

unsafe impl ::protobuf::Singular for Kind {
  fn repeated_new(_private: ::protobuf::__internal::Private) -> ::protobuf::Repeated<Self> {
    ::protobuf::__internal::runtime::new_enum_repeated()
  }

  unsafe fn repeated_free(_private: ::protobuf::__internal::Private, f: &mut ::protobuf::Repeated<Self>) {
    unsafe { ::protobuf::__internal::runtime::free_enum_repeated(f) }
  }

  fn repeated_len(_private: ::protobuf::__internal::Private, r: ::protobuf::View<::protobuf::Repeated<Self>>) -> usize {
    ::protobuf::__internal::runtime::cast_enum_repeated_view(r).len()
  }

  fn repeated_push(_private: ::protobuf::__internal::Private, r: ::protobuf::Mut<::protobuf::Repeated<Self>>, val: impl ::protobuf::IntoProxied<Kind>) {
    ::protobuf::__internal::runtime::cast_enum_repeated_mut(r).push(val.into_proxied(::protobuf::__internal::Private))
  }

  fn repeated_clear(_private: ::protobuf::__internal::Private, r: ::protobuf::Mut<::protobuf::Repeated<Self>>) {
    ::protobuf::__internal::runtime::cast_enum_repeated_mut(r).clear()
  }

  unsafe fn repeated_get_unchecked(
      _private: ::protobuf::__internal::Private,
      r: ::protobuf::View<::protobuf::Repeated<Self>>,
      index: usize,
  ) -> ::protobuf::View<Kind> {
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
      val: impl ::protobuf::IntoProxied<Kind>,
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
unsafe extern "C" {
  fn proto2_rust_thunk_Message_shop_Item_new() -> ::protobuf::__internal::runtime::RawMessage;
  fn proto2_rust_thunk_Message_shop_Item_default_instance() -> ::protobuf::__internal::runtime::RawMessage;
  fn proto2_rust_thunk_shop_Item_name_has(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> bool;
  fn proto2_rust_thunk_shop_Item_name_clear(raw_msg: ::protobuf::__internal::runtime::RawMessage);
  fn proto2_rust_thunk_shop_Item_name_get(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> ::protobuf::__internal::runtime::PtrAndLen;
  fn proto2_rust_thunk_shop_Item_name_set(raw_msg: ::protobuf::__internal::runtime::RawMessage, val: ::protobuf::__internal::runtime::CppStdString);

  fn proto2_rust_thunk_shop_Item_kind_has(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> bool;
  fn proto2_rust_thunk_shop_Item_kind_clear(raw_msg: ::protobuf::__internal::runtime::RawMessage);
  fn proto2_rust_thunk_shop_Item_kind_get(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> super::shop_item_proto::item::Kind;
  fn proto2_rust_thunk_shop_Item_kind_set(raw_msg: ::protobuf::__internal::runtime::RawMessage, val: super::shop_item_proto::item::Kind);

  fn proto2_rust_thunk_shop_Item_picture_has(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> bool;
  fn proto2_rust_thunk_shop_Item_picture_clear(raw_msg: ::protobuf::__internal::runtime::RawMessage);
  fn proto2_rust_thunk_shop_Item_picture_cord_is_flat(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> bool;
  fn proto2_rust_thunk_shop_Item_picture_get_cord_borrowed(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> ::protobuf::__internal::runtime::PtrAndLen;
  fn proto2_rust_thunk_shop_Item_picture_get_cord_owned(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> ::protobuf::__internal::runtime::CppStdString;
  fn proto2_rust_thunk_shop_Item_picture_set(raw_msg: ::protobuf::__internal::runtime::RawMessage, val: ::protobuf::__internal::runtime::CppStdString);

  fn proto2_rust_thunk_shop_Item_parts_get(msg: ::protobuf::__internal::runtime::RawMessage) -> ::protobuf::__internal::runtime::RawMap;
  fn proto2_rust_thunk_shop_Item_parts_get_mut(msg: ::protobuf::__internal::runtime::RawMessage,) -> ::protobuf::__internal::runtime::RawMap;
  fn proto2_rust_thunk_shop_Item_parts_set(
      raw_msg: ::protobuf::__internal::runtime::RawMessage,
      value: ::protobuf::__internal::runtime::RawMap);

  fn proto2_rust_thunk_shop_Item_other_kinds_get_mut(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> ::protobuf::__internal::runtime::RawRepeatedField;
  fn proto2_rust_thunk_shop_Item_other_kinds_get(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> ::protobuf::__internal::runtime::RawRepeatedField;
  fn proto2_rust_thunk_shop_Item_other_kinds_move_set(raw_msg: ::protobuf::__internal::runtime::RawMessage, value: ::protobuf::__internal::runtime::RawRepeatedField);

  fn proto2_rust_thunk_shop_Item_weight_has(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> bool;
  fn proto2_rust_thunk_shop_Item_weight_clear(raw_msg: ::protobuf::__internal::runtime::RawMessage);
  fn proto2_rust_thunk_shop_Item_weight_get(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> f64;
  fn proto2_rust_thunk_shop_Item_weight_set(raw_msg: ::protobuf::__internal::runtime::RawMessage, val: f64);

  fn proto2_rust_thunk_shop_Item_code_has(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> bool;
  fn proto2_rust_thunk_shop_Item_code_clear(raw_msg: ::protobuf::__internal::runtime::RawMessage);
  fn proto2_rust_thunk_shop_Item_code_get(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> i64;
  fn proto2_rust_thunk_shop_Item_code_set(raw_msg: ::protobuf::__internal::runtime::RawMessage, val: i64);

  fn proto2_rust_thunk_shop_Item_set_has(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> bool;
  fn proto2_rust_thunk_shop_Item_set_clear(raw_msg: ::protobuf::__internal::runtime::RawMessage);
  fn proto2_rust_thunk_shop_Item_set_get(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> ::protobuf::__internal::runtime::RawMessage;
  fn proto2_rust_thunk_shop_Item_set_get_mut(raw_msg: ::protobuf::__internal::runtime::RawMessage)
     -> ::protobuf::__internal::runtime::RawMessage;
  fn proto2_rust_thunk_shop_Item_set_set(raw_msg: ::protobuf::__internal::runtime::RawMessage,
                    field_msg: ::protobuf::__internal::runtime::RawMessage);

  fn proto2_rust_thunk_shop_Item_type_case(raw_msg: ::protobuf::__internal::runtime::RawMessage) -> super::shop_item_proto::item::TypeCase;
}

impl<'a> ItemMut<'a> {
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

impl<'a> ItemView<'a> {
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

impl ::protobuf::OwnedMessageInterop for Item {
  unsafe fn __unstable_take_ownership_of_raw_message(msg: *mut ::std::ffi::c_void) -> Self {
    let raw = ::protobuf::__internal::runtime::RawMessage::new(msg as *mut _).unwrap();
    let inner = unsafe { ::protobuf::__internal::runtime::OwnedMessageInner::<Item>::wrap_raw(raw) };
    Self { inner }
  }

  fn __unstable_leak_raw_message(self) -> *mut ::std::ffi::c_void {
    let s = ::std::mem::ManuallyDrop::new(self);
    s.raw_msg().as_ptr() as *mut _
  }
}

impl<'a> ::protobuf::MessageViewInterop<'a> for ItemView<'a> {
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
impl ::protobuf::MessageDescriptorInterop for Item {
  fn __unstable_get_descriptor() -> *const ::std::ffi::c_void {
    unsafe { ::protobuf::__internal::runtime::proto2_rust_Message_get_descriptor(<ItemView as ::std::default::Default>::default().raw_msg()) }
  }
}
impl ::protobuf::WithReflection for Item {}

