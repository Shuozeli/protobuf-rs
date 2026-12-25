//! What the runtime needs to know about a class.

use protoc_rs_generator::{call, sub, Printer};

use super::MessageGenerator;

impl MessageGenerator<'_> {
    /// Writes the function that says how to make new messages.
    pub(super) fn write_message_creator(&self, p: &mut Printer) {
        if self.needs_arena_destructor() {
            p.emit(
                vec![],
                r#"
                constexpr auto $Msg$::_Internal::NewImpl() {
                  return $pbi$::MessageCreator(&$Msg$::_Internal::PlacementNew,
                                               sizeof($Msg$), alignof($Msg$));
                }
                "#,
            );
            return;
        }
        let needs_copy = |id| {
            let is_oneof = self.context.real_oneof(id).is_some();
            !is_oneof && !self.field(id).has_trivial_zero_default()
        };
        let mut fields = self.node().fields.iter();
        let copy_type = if self.has_extension_ranges() || fields.any(|id| needs_copy(*id)) {
            "CopyInit"
        } else {
            "ZeroInit"
        };
        p.emit(
            vec![sub("copy_type", copy_type)],
            r#"
            constexpr auto $Msg$::_Internal::NewImpl() {
              return $pbi$::MessageCreator::$copy_type$(sizeof($Msg$), alignof($Msg$));
            }
            "#,
        );
    }

    pub(super) fn write_class_data(&self, p: &mut Printer) {
        let write_is_initialized = |p: &mut Printer| {
            if self.needs_is_initialized() {
                p.emit(
                    vec![],
                    r#"
                    $Msg$::IsInitializedImpl,
                    "#,
                );
            } else {
                p.emit(
                    vec![],
                    r#"
                    nullptr,  // IsInitialized
                    "#,
                );
            }
        };
        let write_methods = |p: &mut Printer| {
            if !self.has_generated_methods() || self.is_map_entry() {
                p.emit(
                    vec![],
                    r#"
                    &$Msg$::ClearImpl, Super_::ByteSizeLongImpl,
                        Super_::_InternalSerializeImpl,
                    "#,
                );
            } else if self.has_simple_base_class() {
                p.emit(
                    vec![],
                    r#"
                    &$Msg$::Clear, &$Msg$::ByteSizeLong, &$Msg$::_InternalSerialize,
                    "#,
                );
            } else {
                p.emit(
                    vec![],
                    r#"
                    &Clear, &ByteSizeLong, &_InternalSerialize,
                    "#,
                );
            }
        };
        let write_tracker = |p: &mut Printer| {
            if self.context.has_tracker(self.id) {
                p.emit(
                    vec![],
                    r#"
                    &Impl_::TrackerOnGetMetadata,
                    "#,
                );
            } else {
                p.emit(
                    vec![],
                    r#"
                    nullptr,  // tracker
                    "#,
                );
            }
        };
        if !self.has_descriptor_methods() {
            p.emit(
                vec![
                    call("is_initialized", write_is_initialized),
                    call("custom_vtable_methods", write_methods),
                ],
                r#"
                constexpr auto $Msg$::_Internal::GenerateClassData() {
                  return $pbi$::ClassData{
                      $is_initialized$,
                      &$Msg$::MergeImpl,
                      Super_::GetNewImpl<$Msg$>(),
#if defined(PROTOBUF_CUSTOM_VTABLE)
                      &$Msg$::SharedDtor,
                      $custom_vtable_methods$,
#endif  // PROTOBUF_CUSTOM_VTABLE
                      PROTOBUF_FIELD_OFFSET($Msg$, $cached_size$),
                      "$full_name$",
                  };
                }
                "#,
            );
            return;
        }
        p.emit(
            vec![
                call("is_initialized", write_is_initialized),
                call("custom_vtable_methods", write_methods),
                sub("index_in_file_messages", self.index),
                call("tracker_on_get_metadata", write_tracker),
            ],
            r#"
            constexpr auto $Msg$::_Internal::GenerateClassData() {
              return $pbi$::ClassData{
                  $is_initialized$,
                  &$Msg$::MergeImpl,
                  Super_::GetNewImpl<$Msg$>(),
#if defined(PROTOBUF_CUSTOM_VTABLE)
                  &$Msg$::SharedDtor,
                  $custom_vtable_methods$,
#endif  // PROTOBUF_CUSTOM_VTABLE
                  PROTOBUF_FIELD_OFFSET($Msg$, $cached_size$),
                  &file_reflection_data[$index_in_file_messages$],
              };
            }
            "#,
        );
    }

    /// Writes the getter of the class data.
    pub(super) fn write_class_data_getter(&self, p: &mut Printer) {
        if self.has_descriptor_methods() {
            p.emit(
                vec![],
                r#"
                PROTOBUF_ATTRIBUTE_WEAK const $pbi$::ClassData* $nonnull$
                $Msg$::GetClassData() const {
                  $pbi$::PrefetchToLocalCache(&$globals$);
                  $pbi$::PrefetchToLocalCache(
                      $pbi$::MessageGlobalsBase::ToParseTableBase(&$globals$));
                  return &$globals$.class_data;
                }
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                PROTOBUF_ATTRIBUTE_WEAK const $pbi$::ClassData* $nonnull$
                $Msg$::GetClassData() const {
                  return &$globals$.class_data;
                }
                "#,
            );
        }
    }
}
