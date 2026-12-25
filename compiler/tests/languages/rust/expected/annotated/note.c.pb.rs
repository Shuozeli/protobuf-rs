const _: () = ::protobuf::__internal::assert_compatible_gencode_version("0.37.1-release");
#[allow(non_camel_case_types)]
pub struct Note {
  inner: ::protobuf::__internal::runtime::OwnedMessageInner<Note>
}

impl ::protobuf::Message for Note {
  type MessageView<'msg> = NoteView<'msg>;
  type MessageMut<'msg> = NoteMut<'msg>;
}

impl ::std::default::Default for Note {
  fn default() -> Self {
    Self::new()
  }
}

impl ::std::fmt::Debug for Note {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    ::protobuf::__internal::runtime::debug_string(self.raw_msg(), f)
  }
}

// SAFETY:
// - `Note` is `Sync` because it does not implement interior mutability.
//    Neither does `NoteMut`.
unsafe impl ::std::marker::Sync for Note {}

// SAFETY:
// - `Note` is `Send` because it uniquely owns its arena and does
//   not use thread-local data.
unsafe impl ::std::marker::Send for Note {}

impl ::protobuf::Proxied for Note {
  type View<'msg> = NoteView<'msg>;
}

impl ::protobuf::__internal::SealedInternal for Note {}

impl ::protobuf::MutProxied for Note {
  type Mut<'msg> = NoteMut<'msg>;
}

#[derive(Copy, Clone)]
#[allow(dead_code)]
pub struct NoteView<'msg> {
  inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Note>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for NoteView<'msg> {}

impl<'msg> ::protobuf::MessageView<'msg> for NoteView<'msg> {
  type Message = Note;
}

impl ::std::fmt::Debug for NoteView<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    ::protobuf::__internal::runtime::debug_string(self.raw_msg(), f)
  }
}

impl ::std::default::Default for NoteView<'_> {
  fn default() -> NoteView<'static> {
    unsafe {
      ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(proto2_rust_thunk_Message_Note_default_instance())
    }
    .into()
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageViewInner<'msg, Note>> for NoteView<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageViewInner<'msg, Note>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> NoteView<'msg> {
  fn raw_msg(&self) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }

  pub fn to_owned(&self) -> Note {
    ::protobuf::IntoProxied::into_proxied(*self, ::protobuf::__internal::Private)
  }

  // lines: repeated string
  // Unsupported field! :(

}

// SAFETY:
// - `NoteView` is `Sync` because it does not support mutation.
unsafe impl ::std::marker::Sync for NoteView<'_> {}

// SAFETY:
// - `NoteView` is `Send` because while its alive a `NoteMut` cannot.
// - `NoteView` does not use thread-local data.
unsafe impl ::std::marker::Send for NoteView<'_> {}

impl<'msg> ::protobuf::AsView for NoteView<'msg> {
  type Proxied = Note;
  fn as_view(&self) -> ::protobuf::View<'msg, Note> {
    *self
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for NoteView<'msg> {
  fn into_view<'shorter>(self) -> NoteView<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

impl<'msg> ::protobuf::IntoProxied<Note> for NoteView<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Note {
    let dst = Note::new();
    unsafe { ::protobuf::__internal::runtime::proto2_rust_Message_copy_from(dst.inner.raw(), self.inner.raw()) };
    dst
  }
}

impl<'msg> ::protobuf::IntoProxied<Note> for NoteMut<'msg> {
  fn into_proxied(self, _private: ::protobuf::__internal::Private) -> Note {
    ::protobuf::IntoProxied::into_proxied(::protobuf::IntoView::into_view(self), _private)
  }
}

impl ::protobuf::__internal::runtime::CppMapTypeConversions for Note {
    fn get_prototype() -> ::protobuf::__internal::runtime::FfiMapValue {
        ::protobuf::__internal::runtime::FfiMapValue::make_message(<NoteView as ::std::default::Default>::default().raw_msg())
    }

    fn to_map_value(self) -> ::protobuf::__internal::runtime::FfiMapValue {
        ::protobuf::__internal::runtime::FfiMapValue::make_message(std::mem::ManuallyDrop::new(self).raw_msg())
    }

    unsafe fn from_map_value<'b>(value: ::protobuf::__internal::runtime::FfiMapValue) -> NoteView<'b> {
        debug_assert_eq!(value.tag, ::protobuf::__internal::runtime::FfiMapValueTag::Message);
        unsafe { ::protobuf::__internal::runtime::MessageViewInner::wrap_raw(value.val.m).into() }
    }

    unsafe fn mut_from_map_value<'b>(value: ::protobuf::__internal::runtime::FfiMapValue) -> NoteMut<'b> {
        debug_assert_eq!(value.tag, ::protobuf::__internal::runtime::FfiMapValueTag::Message);
        let inner = unsafe { ::protobuf::__internal::runtime::MessageMutInner::wrap_raw(value.val.m) };
        NoteMut { inner }
    }
}
impl ::protobuf::__internal::EntityType for Note {
    type Tag = ::protobuf::__internal::entity_tag::MessageTag;
}

impl<'msg> ::protobuf::__internal::EntityType for NoteView<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::ViewProxyTag;
}

impl<'msg> ::protobuf::__internal::EntityType for NoteMut<'msg> {
    type Tag = ::protobuf::__internal::entity_tag::MutProxyTag;
}

#[allow(dead_code)]
#[allow(non_camel_case_types)]
pub struct NoteMut<'msg> {
  inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Note>,
}

impl<'msg> ::protobuf::__internal::SealedInternal for NoteMut<'msg> {}

impl<'msg> ::protobuf::MessageMut<'msg> for NoteMut<'msg> {
  type Message = Note;
}

impl ::std::fmt::Debug for NoteMut<'_> {
  fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result {
    ::protobuf::__internal::runtime::debug_string(self.raw_msg(), f)
  }
}

impl<'msg> From<::protobuf::__internal::runtime::MessageMutInner<'msg, Note>> for NoteMut<'msg> {
  fn from(inner: ::protobuf::__internal::runtime::MessageMutInner<'msg, Note>) -> Self {
    Self { inner }
  }
}

#[allow(dead_code)]
impl<'msg> NoteMut<'msg> {
  fn raw_msg(&self) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private)
    -> ::protobuf::__internal::runtime::MessageMutInner<'msg, Note> {
    self.inner.reborrow()
  }

  pub fn to_owned(&self) -> Note {
    ::protobuf::AsView::as_view(self).to_owned()
  }

  // lines: repeated string
  // Unsupported field! :(

}

// SAFETY:
// - `NoteMut` does not perform any shared mutation.
unsafe impl ::std::marker::Send for NoteMut<'_> {}

// SAFETY:
// - `NoteMut` does not perform any shared mutation.
unsafe impl ::std::marker::Sync for NoteMut<'_> {}

impl<'msg> ::protobuf::AsView for NoteMut<'msg> {
  type Proxied = Note;
  fn as_view(&self) -> ::protobuf::View<'_, Note> {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::IntoView<'msg> for NoteMut<'msg> {
  fn into_view<'shorter>(self) -> ::protobuf::View<'shorter, Note>
  where
      'msg: 'shorter {
    self.inner.as_view().into()
  }
}

impl<'msg> ::protobuf::AsMut for NoteMut<'msg> {
  type MutProxied = Note;
  fn as_mut(&mut self) -> NoteMut<'_> {
    self.inner.reborrow().into()
  }
}

impl<'msg> ::protobuf::IntoMut<'msg> for NoteMut<'msg> {
  fn into_mut<'shorter>(self) -> NoteMut<'shorter>
  where
      'msg: 'shorter {
    self
  }
}

#[allow(dead_code)]
impl Note {
  pub fn new() -> Self {
    let raw = unsafe { proto2_rust_thunk_Message_Note_new() };
    let inner = unsafe { ::protobuf::__internal::runtime::OwnedMessageInner::<Self>::wrap_raw(raw) };
    Self { inner }
  }

  fn raw_msg(&self) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }

  #[doc(hidden)]
  pub fn as_message_mut_inner(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::MessageMutInner<'_, Note> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner)
  }

  pub fn as_view(&self) -> NoteView<'_> {
    ::protobuf::__internal::runtime::MessageViewInner::view_of_owned(&self.inner).into()
  }

  pub fn as_mut(&mut self) -> NoteMut<'_> {
    ::protobuf::__internal::runtime::MessageMutInner::mut_of_owned(&mut self.inner).into()
  }

  // lines: repeated string
  // Unsupported field! :(

}  // impl Note

impl ::std::ops::Drop for Note {
  #[inline]
  fn drop(&mut self) {
    unsafe { ::protobuf::__internal::runtime::proto2_rust_Message_delete(self.raw_msg()); }
  }
}

impl ::std::clone::Clone for Note {
  fn clone(&self) -> Self {
    self.as_view().to_owned()
  }
}

impl ::protobuf::AsView for Note {
  type Proxied = Self;
  fn as_view(&self) -> NoteView<'_> {
    self.as_view()
  }
}

impl ::protobuf::AsMut for Note {
  type MutProxied = Self;
  fn as_mut(&mut self) -> NoteMut<'_> {
    self.as_mut()
  }
}

unsafe impl ::protobuf::__internal::runtime::CppGetRawMessageMut for NoteMut<'_> {
  fn get_raw_message_mut(&mut self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }
}

unsafe impl ::protobuf::__internal::runtime::CppGetRawMessage for NoteView<'_> {
  fn get_raw_message(&self, _private: ::protobuf::__internal::Private) -> ::protobuf::__internal::runtime::RawMessage {
    self.inner.raw()
  }
}

unsafe extern "C" {
  fn proto2_rust_thunk_Message_Note_new() -> ::protobuf::__internal::runtime::RawMessage;
  fn proto2_rust_thunk_Message_Note_default_instance() -> ::protobuf::__internal::runtime::RawMessage;

}

impl<'a> NoteMut<'a> {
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

impl<'a> NoteView<'a> {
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

impl ::protobuf::OwnedMessageInterop for Note {
  unsafe fn __unstable_take_ownership_of_raw_message(msg: *mut ::std::ffi::c_void) -> Self {
    let raw = ::protobuf::__internal::runtime::RawMessage::new(msg as *mut _).unwrap();
    let inner = unsafe { ::protobuf::__internal::runtime::OwnedMessageInner::<Note>::wrap_raw(raw) };
    Self { inner }
  }

  fn __unstable_leak_raw_message(self) -> *mut ::std::ffi::c_void {
    let s = ::std::mem::ManuallyDrop::new(self);
    s.raw_msg().as_ptr() as *mut _
  }
}

impl<'a> ::protobuf::MessageViewInterop<'a> for NoteView<'a> {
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
impl ::protobuf::MessageDescriptorInterop for Note {
  fn __unstable_get_descriptor() -> *const ::std::ffi::c_void {
    unsafe { ::protobuf::__internal::runtime::proto2_rust_Message_get_descriptor(<NoteView as ::std::default::Default>::default().raw_msg()) }
  }
}
impl ::protobuf::WithReflection for Note {}

// google.protobuf.GeneratedCodeInfo ChYKAgQAEgpub3RlLnByb3RvGIUBIIkB

