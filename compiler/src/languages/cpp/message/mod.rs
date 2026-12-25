//! The classes of messages.

mod byte_size;
mod class;
mod class_data;
mod clear;
mod construct;
mod default_instance;
mod extension_accessors;
mod field_accessors;
mod is_initialized;
mod merge;
mod offsets;
mod presence;
mod serialize;
mod swap;

use std::collections::HashMap;

use crate::analyzer::pool::{self, FieldId, MessageId, OneofId};
use crate::generator::{call, sub, Printer};

use crate::languages::cpp::context::Context;
use crate::languages::cpp::field_layout::FieldLayout;
use crate::languages::cpp::fields::Field;
use crate::languages::cpp::names::camel_case;
use crate::languages::cpp::parse_function::ParseTableWriter;
use crate::languages::cpp::variable::{self, variable, Variable};

/// Writes the code of one message.
pub struct MessageGenerator<'c> {
    context: &'c Context<'c>,
    id: MessageId,
    /// Position in the file.
    index: usize,
    layout: FieldLayout,
    fields: HashMap<FieldId, Field<'c>>,
    parse_table: ParseTableWriter<'c>,
    variables: Vec<Variable>,
}

fn message_variables(context: &Context, id: MessageId) -> Vec<Variable> {
    let node = &context.pool[id];
    let (unknown_type, default_unknown) = if context.is_lite(node.file) {
        (
            "::std::string",
            "::google::protobuf::internal::GetEmptyString",
        )
    } else {
        (
            "::google::protobuf::UnknownFieldSet",
            "::google::protobuf::UnknownFieldSet::default_instance",
        )
    };
    let metadata = "_internal_metadata_";
    let mut variables = vec![
        variable("Msg", context.class_name(id)),
        variable("classtype", context.qualified_class_name(id)),
        variable("full_name", &node.full_name),
        variable("nodiscard", "[[nodiscard]]"),
        variable("unused", "PROTOBUF_FUTURE_ADD_EARLY_WARN_UNUSED"),
        variable("globals", context.globals_name(id)),
        variable("globals_type", context.globals_type(id)),
        variable("cached_size", "_impl_._cached_size_"),
        variable("extensions", "_impl_._extensions_"),
        variable("has_bits", "_impl_._has_bits_"),
        variable("oneof_case", "_impl_._oneof_case_"),
        variable("tracker", "Impl_::_tracker_"),
        variable(
            "unknown_fields",
            format!("{metadata}.unknown_fields<{unknown_type}>({default_unknown})"),
        ),
        variable("unknown_fields_type", unknown_type),
        variable(
            "have_unknown_fields",
            format!("{metadata}.have_unknown_fields()"),
        ),
        variable(
            "mutable_unknown_fields",
            format!("{metadata}.mutable_unknown_fields<{unknown_type}>()"),
        ),
    ];
    variables.extend(context.message_tracker_calls(id));
    variables
}

impl<'c> MessageGenerator<'c> {
    pub fn new(context: &'c Context<'c>, id: MessageId, index: usize) -> Self {
        let layout = context.field_layout(id);
        let fields = context.pool[id].fields.iter();
        let fields = fields.map(|id| (*id, Field::new(context, *id, layout.hasbit(*id))));
        Self {
            context,
            id,
            index,
            fields: fields.collect(),
            parse_table: ParseTableWriter::new(context, id, &layout),
            layout,
            variables: message_variables(context, id),
        }
    }

    pub fn id(&self) -> MessageId {
        self.id
    }

    fn node(&self) -> &'c pool::Message {
        &self.context.pool[self.id]
    }

    fn field(&self, id: FieldId) -> &Field<'c> {
        &self.fields[&id]
    }

    fn with_variables(&self, p: &mut Printer, write: impl FnOnce(&mut Printer)) {
        variable::with(p, &self.variables, write);
    }

    fn oneofs(&self) -> Vec<OneofId> {
        self.context.real_oneofs(self.id)
    }

    fn oneof_fields(&self, oneof: OneofId) -> &'c [FieldId] {
        &self.context.pool[oneof].fields
    }

    fn oneof_name(&self, oneof: OneofId) -> &'c str {
        &self.context.pool[oneof].name
    }

    fn camel_case_name(&self, field: FieldId) -> String {
        camel_case(&self.context.pool[field].name, true)
    }

    /// The members first and then the fields in oneofs.
    fn members_and_oneof_fields(&self) -> Vec<FieldId> {
        let mut fields = self.layout.order.clone();
        let in_oneof = self.node().fields.iter();
        fields.extend(in_oneof.filter(|id| self.context.real_oneof(**id).is_some()));
        fields
    }

    fn is_map_entry(&self) -> bool {
        self.context.pool.is_map_entry(self.id)
    }

    fn is_message_set(&self) -> bool {
        self.context.pool.is_message_set(self.id)
    }

    fn has_extension_ranges(&self) -> bool {
        !self.node().extension_ranges.is_empty()
    }

    fn has_simple_base_class(&self) -> bool {
        self.context.has_simple_base_class(self.id)
    }

    fn has_descriptor_methods(&self) -> bool {
        self.context.has_descriptor_methods(self.node().file)
    }

    fn has_generated_methods(&self) -> bool {
        self.context.has_generated_methods(self.node().file)
    }

    fn has_required_fields(&self) -> bool {
        let mut fields = self.node().fields.iter();
        fields.any(|id| self.context.pool[*id].is_required())
    }

    fn write_comment(&self, p: &mut Printer, field: FieldId) {
        p.format("// $1$\n", &[&self.context.field_comment(field)]);
    }

    /// Writes the functions of the class that are not inline.
    pub fn write_class_methods(&self, p: &mut Printer) {
        if self.context.generates_class(self.id) {
            self.with_variables(p, |p| {
                if self.is_map_entry() {
                    self.write_map_entry_methods(p);
                } else {
                    self.write_message_methods(p);
                }
            });
        }
    }

    fn write_accessor_annotations(&self, p: &mut Printer) {
        if !self.context.options.annotate_accessors {
            return;
        }
        for id in &self.node().fields {
            p.emit(
                vec![sub("field", self.context.field_name(*id))],
                r#"
                volatile bool $Msg$::$field$_AccessedNoStrip;
                "#,
            );
        }
    }

    fn write_map_entry_methods(&self, p: &mut Printer) {
        p.emit(
            vec![
                call("annotate_accessors", |p| self.write_accessor_annotations(p)),
                call("class_data", |p| self.write_class_data_getter(p)),
            ],
            r#"
            #if defined(PROTOBUF_CUSTOM_VTABLE)
            $Msg$::$Msg$() : Super_(&$globals$.class_data) {}
            $Msg$::$Msg$($pb$::Arena* $nullable$ arena)
                : Super_(arena, &$globals$.class_data) {}
            #else   // PROTOBUF_CUSTOM_VTABLE
            $Msg$::$Msg$() : Super_() {}
            $Msg$::$Msg$($pb$::Arena* $nullable$ arena) : Super_(arena) {}
            #endif  // PROTOBUF_CUSTOM_VTABLE
            $annotate_accessors$;
            $class_data$;
            "#,
        );
    }

    fn write_any_methods(&self, p: &mut Printer) {
        let write_field_descriptors = |p: &mut Printer| {
            if self.has_descriptor_methods() {
                p.emit(
                    vec![],
                    r#"
                    $nodiscard $bool $Msg$::GetAnyFieldDescriptors(
                        const $pb$::Message& message,
                        const $pb$::FieldDescriptor** type_url_field,
                        const $pb$::FieldDescriptor** value_field) {
                      return ::_pbi::GetAnyFieldDescriptors(message, type_url_field, value_field);
                    }
                    "#,
                );
            }
        };
        p.emit(
            vec![call("any_field_descriptor", write_field_descriptors)],
            r#"
            $any_field_descriptor$;
            $nodiscard $bool $Msg$::ParseAnyTypeUrl(
                ::absl::string_view type_url,
                std::string* $nonnull$ full_type_name) {
              return ::_pbi::ParseAnyTypeUrl(type_url, full_type_name);
            }
            "#,
        );
    }

    fn write_message_methods(&self, p: &mut Printer) {
        if self.context.is_any(self.id) {
            self.write_any_methods(p);
        }
        for id in &self.node().fields {
            self.field(*id).non_inline_accessors(p);
            if self.is_in_other_file(*id) {
                self.write_field_clear(p, *id, "");
            }
        }
        self.write_structors(p);
        p.print_raw("\n");
        if !self.oneofs().is_empty() {
            self.write_oneof_clear(p);
            p.print_raw("\n");
        }
        self.write_class_data_getter(p);
        if self.has_generated_methods() {
            self.write_clear(p);
            p.print_raw("\n");
            self.write_serialize(p);
            p.print_raw("\n");
            self.write_byte_size(p);
            p.print_raw("\n");
            self.write_merge(p);
            p.print_raw("\n");
            self.write_copy_from(p);
            p.print_raw("\n");
            self.write_is_initialized(p);
            p.print_raw("\n");
        }
        self.write_swap(p);
        p.print_raw("\n");
        self.write_other_methods(p);
    }

    fn write_other_methods(&self, p: &mut Printer) {
        let write_get_metadata = |p: &mut Printer| {
            // The same as in the base class but without a virtual call.
            if self.has_descriptor_methods() {
                p.emit(
                    vec![],
                    r#"
                    $pb$::Metadata $Msg$::GetMetadata() const {
                      return Super_::GetMetadataImpl($globals$.class_data);
                    }
                    "#,
                );
            }
        };
        let write_post_loop_handler = |p: &mut Printer| {
            if self.context.needs_post_loop_handler(self.id) {
                p.emit(
                    vec![],
                    r#"
                    const char* $nullable$ $Msg$::PostLoopHandler(
                        MessageLite* $nonnull$ msg,
                        const char* $nullable$ ptr,
                        ::_pbi::ParseContext* $nonnull$ ctx) {
                      $Msg$& this_ = *static_cast<$Msg$*>(msg);
                      $annotate_deserialize$;
                      return ptr;
                    }
                    "#,
                );
            }
        };
        let write_tracker = |p: &mut Printer| {
            if self.context.has_tracker(self.id) {
                p.emit(
                    vec![],
                    r#"
                    $pb$::AccessListener<$classtype$> $Msg$::$tracker$(
                        &FullMessageName);
                    "#,
                );
            }
        };
        p.emit(
            vec![
                call("annotate_accessor_definition", |p| {
                    self.write_accessor_annotations(p);
                }),
                call("get_metadata", write_get_metadata),
                call("post_loop_handler", write_post_loop_handler),
                call("tracker_decl", write_tracker),
            ],
            r#"
            $annotate_accessor_definition$;
            $get_metadata$;
            $post_loop_handler$;
            $tracker_decl$;
            "#,
        );
    }
}
