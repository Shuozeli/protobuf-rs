//! The accessors for extensions of a message.

use protoc_rs_generator::Printer;

/// Writes the declarations and definitions, which are templates and so do not
/// depend on the extensions.
pub(super) fn write_extension_accessors(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed,
                  typename = typename _proto_TypeTraits::Singular>
        PROTOBUF_FUTURE_ADD_NODISCARD inline bool HasExtension(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id) const {
          $annotate_extension_has$;
          return $extensions$.Has(id.number());
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        inline void ClearExtension(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id) {
          $extensions$.ClearExtension(id.number());
          $annotate_extension_clear$;
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed,
                  typename = typename _proto_TypeTraits::Repeated>
        PROTOBUF_FUTURE_ADD_NODISCARD inline int ExtensionSize(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id) const {
          $annotate_extension_repeated_size$;
          return $extensions$.ExtensionSize(id.number());
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed,
                  ::std::enable_if_t<!_proto_TypeTraits::kLifetimeBound, int> = 0>
        PROTOBUF_FUTURE_ADD_NODISCARD inline
            typename _proto_TypeTraits::Singular::ConstType
            GetExtension(const $pbi$::ExtensionIdentifier<
                         $Msg$, _proto_TypeTraits, _field_type, _is_packed>& id)
                const {
          $annotate_extension_get$;
          return _proto_TypeTraits::Get(id.number(), $extensions$, id.default_value());
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed,
                  ::std::enable_if_t<_proto_TypeTraits::kLifetimeBound, int> = 0>
        PROTOBUF_FUTURE_ADD_NODISCARD inline
            typename _proto_TypeTraits::Singular::ConstType
            GetExtension(const $pbi$::ExtensionIdentifier<
                         $Msg$, _proto_TypeTraits, _field_type, _is_packed>& id)
                const ABSL_ATTRIBUTE_LIFETIME_BOUND {
          $annotate_extension_get$;
          return _proto_TypeTraits::Get(*this, id.number(), $extensions$,
                                        id.default_value());
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        inline typename _proto_TypeTraits::Singular::MutableType MutableExtension(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id)
            ABSL_ATTRIBUTE_LIFETIME_BOUND {
          $annotate_extension_mutable$;
          return _proto_TypeTraits::Mutable(*this, id.number(), _field_type,
                                            &$extensions$);
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        inline void SetExtension(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id,
            typename _proto_TypeTraits::Singular::ConstType value) {
          _proto_TypeTraits::Set(*this, id.number(), _field_type, value, &$extensions$);
          $annotate_extension_set$;
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        inline void SetAllocatedExtension(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id,
            typename _proto_TypeTraits::Singular::MutableType value) {
          _proto_TypeTraits::SetAllocated(*this, id.number(), _field_type, value,
                                          &$extensions$);
          $annotate_extension_set$;
        }
        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        inline void UnsafeArenaSetAllocatedExtension(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id,
            typename _proto_TypeTraits::Singular::MutableType value) {
          _proto_TypeTraits::UnsafeArenaSetAllocated(
              *this, id.number(), _field_type, value, &$extensions$);
          $annotate_extension_set$;
        }
        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        [[nodiscard]] inline typename _proto_TypeTraits::Singular::MutableType
        ReleaseExtension(const $pbi$::ExtensionIdentifier<
                         $Msg$, _proto_TypeTraits, _field_type, _is_packed>& id) {
          $annotate_extension_release$;
          return _proto_TypeTraits::Release(*this, id.number(), _field_type,
                                            &$extensions$);
        }
        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        inline typename _proto_TypeTraits::Singular::MutableType
        UnsafeArenaReleaseExtension(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id) {
          $annotate_extension_release$;
          return _proto_TypeTraits::UnsafeArenaRelease(
              *this, id.number(), _field_type, &$extensions$);
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed,
                  ::std::enable_if_t<!_proto_TypeTraits::kLifetimeBound, int> = 0>
        PROTOBUF_FUTURE_ADD_NODISCARD inline
            typename _proto_TypeTraits::Repeated::ConstType
            GetExtension(
                const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                                 _field_type, _is_packed>& id,
                int index) const {
          $annotate_repeated_extension_get$;
          return _proto_TypeTraits::Get(id.number(), $extensions$, index);
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed,
                  ::std::enable_if_t<_proto_TypeTraits::kLifetimeBound, int> = 0>
        PROTOBUF_FUTURE_ADD_NODISCARD inline
            typename _proto_TypeTraits::Repeated::ConstType
            GetExtension(
                const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                                 _field_type, _is_packed>& id,
                int index) const ABSL_ATTRIBUTE_LIFETIME_BOUND {
          $annotate_repeated_extension_get$;
          return _proto_TypeTraits::Get(id.number(), $extensions$, index);
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        inline typename _proto_TypeTraits::Repeated::MutableType MutableExtension(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id,
            int index) ABSL_ATTRIBUTE_LIFETIME_BOUND {
          $annotate_repeated_extension_mutable$;
          return _proto_TypeTraits::Mutable(id.number(), index, &$extensions$);
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        inline void SetExtension(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id,
            int index, typename _proto_TypeTraits::Repeated::ConstType value) {
          _proto_TypeTraits::Set(id.number(), index, value, &$extensions$);
          $annotate_repeated_extension_set$;
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        inline typename _proto_TypeTraits::Repeated::MutableType AddExtension(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id)
            ABSL_ATTRIBUTE_LIFETIME_BOUND {
          typename _proto_TypeTraits::Repeated::MutableType to_add =
              _proto_TypeTraits::Add(*this, id.number(), _field_type,
                                     &$extensions$);
          $annotate_repeated_extension_add_mutable$;
          return to_add;
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        inline void AddExtension(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id,
            typename _proto_TypeTraits::Repeated::ConstType value) {
          _proto_TypeTraits::Add(*this, id.number(), _field_type, _is_packed,
                                 value, &$extensions$);
          $annotate_repeated_extension_add$;
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        PROTOBUF_FUTURE_ADD_NODISCARD inline const typename _proto_TypeTraits::
            Repeated::RepeatedFieldType&
            GetRepeatedExtension(
                const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                                 _field_type, _is_packed>& id)
                const ABSL_ATTRIBUTE_LIFETIME_BOUND {
          $annotate_repeated_extension_list$;
          return _proto_TypeTraits::GetRepeated(id.number(), $extensions$);
        }

        template <typename _proto_TypeTraits, $pbi$::FieldType _field_type,
                  bool _is_packed>
        inline typename _proto_TypeTraits::Repeated::RepeatedFieldType* $nonnull$
        MutableRepeatedExtension(
            const $pbi$::ExtensionIdentifier<$Msg$, _proto_TypeTraits,
                                             _field_type, _is_packed>& id)
            ABSL_ATTRIBUTE_LIFETIME_BOUND {
          $annotate_repeated_extension_list_mutable$;
          return _proto_TypeTraits::MutableRepeated(
              *this, id.number(), _field_type, _is_packed, &$extensions$);
        }
        "#,
    );
}
