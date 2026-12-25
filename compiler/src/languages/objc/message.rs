//! Messages.

use crate::analyzer::pool::{Field, FileId, Message, MessageId, ValueKind};
use crate::generator::{call, sub, Printer};
use crate::languages::objc::comments::CommentStyle;
use crate::languages::objc::context::{class_reference, class_reference_declaration, Context};
use crate::languages::objc::enumeration::write_string_literals;
use crate::languages::objc::extension::ExtensionGenerator;
use crate::languages::objc::field::FieldGenerator;
use crate::languages::objc::field_types::flags_expression;
use crate::languages::objc::oneof::OneofGenerator;
use crate::languages::objc::text_format::DecodeData;
use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;

/// Order of the members in the storage of a message, which avoids gaps
/// between them.
fn storage_group(field: &Field) -> u8 {
    if field.is_repeated() {
        return 3;
    }
    match field.value_kind() {
        ValueKind::Float | ValueKind::Int32 | ValueKind::Uint32 | ValueKind::Enum => 2,
        ValueKind::String | ValueKind::Message => 3,
        ValueKind::Double | ValueKind::Int64 | ValueKind::Uint64 => 4,
        // Stored in bits instead of members.
        ValueKind::Bool => 5,
    }
}

/// Extension ranges in ascending order. Ranges without a gap between them are
/// merged. The end is exclusive.
fn merged_extension_ranges(message: &Message) -> Vec<(i32, i32)> {
    let ranges = message.extension_ranges.iter();
    let mut ranges: Vec<(i32, i32)> = ranges.map(|range| (range.start, range.end)).collect();
    ranges.sort_unstable();
    let mut merged: Vec<(i32, i32)> = Vec::new();
    for (start, end) in ranges {
        match merged.last_mut() {
            Some(last) if last.1 == start => last.1 = end,
            _ => merged.push((start, end)),
        }
    }
    merged
}

pub struct MessageGenerator<'a> {
    context: &'a Context<'a>,
    message: &'a Message,
    class: String,
    deprecated_attribute: String,
    fields: Vec<FieldGenerator<'a>>,
    oneofs: Vec<OneofGenerator<'a>>,
    /// The extensions declared in the message.
    extensions: Vec<Rc<ExtensionGenerator<'a>>>,
    /// Number of 32-bit integers for the bits that tell which fields are set
    /// and for the oneofs, which come after them.
    has_storage_size: usize,
    decode_data: DecodeData,
}

impl<'a> MessageGenerator<'a> {
    pub fn new(
        context: &'a Context<'a>,
        id: MessageId,
        extensions: Vec<Rc<ExtensionGenerator<'a>>>,
    ) -> Result<Self, String> {
        let pool = context.pool;
        let message = &pool[id];
        let fields = message.fields.iter();
        let mut fields: Vec<_> = fields.map(|id| FieldGenerator::new(context, *id)).collect();
        let oneofs = message.oneofs.iter().filter(|id| !pool.is_synthetic(**id));
        let oneofs: Vec<_> = oneofs.map(|id| OneofGenerator::new(context, *id)).collect();
        let bits = fields
            .iter_mut()
            .fold(0, |used, field| field.assign_bits(used));
        let oneof_index_base = bits.div_ceil(32).max(1);
        for field in &mut fields {
            field.set_oneof_index_base(oneof_index_base);
        }
        let options = message.settings.options.as_ref();
        let deprecated_attribute = context.inherited_deprecated_attribute(
            options.and_then(|options| options.deprecated),
            &message.full_name,
            message.file,
        );
        let mut generator = Self {
            context,
            message,
            class: context.names.class(id),
            deprecated_attribute,
            has_storage_size: oneof_index_base + oneofs.len(),
            fields,
            oneofs,
            extensions,
            decode_data: DecodeData::default(),
        };
        generator.decode_data = generator.make_decode_data()?;
        Ok(generator)
    }

    fn make_decode_data(&self) -> Result<DecodeData, String> {
        let mut data = DecodeData::default();
        let fields = self.fields_by_number().into_iter();
        for field in fields.filter(|field| field.has_custom_text_name()) {
            let text_name = self.context.names.text_format_field(field.id);
            data.add(field.field.number, field.name(), text_name)?;
        }
        Ok(data)
    }

    fn fields_by_number(&self) -> Vec<&FieldGenerator<'a>> {
        let mut fields: Vec<_> = self.fields.iter().collect();
        fields.sort_by_key(|field| field.field.number);
        fields
    }

    pub fn has_oneofs(&self) -> bool {
        !self.oneofs.is_empty()
    }

    fn containing_class(&self) -> Option<String> {
        let containing_type = self.message.containing_type;
        containing_type.map(|id| self.context.names.class(id))
    }

    /// Adds what the header has to declare before the class.
    pub fn add_forward_declarations(
        &self,
        includes_imported_types: bool,
        declarations: &mut BTreeSet<String>,
    ) {
        for field in &self.fields {
            field.add_forward_declarations(includes_imported_types, declarations);
        }
    }

    /// Adds the classes that the source refers to.
    pub fn add_class_references(&self, declarations: &mut BTreeSet<String>) {
        declarations.insert(class_reference_declaration(&self.class));
        for field in &self.fields {
            field.add_class_references(declarations);
        }
        let containing_class = self.containing_class();
        declarations.extend(containing_class.map(|class| class_reference_declaration(&class)));
    }

    /// Adds the other files that have the types of the fields.
    pub fn add_needed_files(&self, files: &mut HashSet<FileId>) {
        for field in &self.fields {
            field.add_needed_files(files);
        }
    }

    pub fn write_header(&self, p: &mut Printer) {
        p.push_variables(vec![sub("classname", &self.class)]);
        p.emit(
            vec![
                call("field_numbers", |p| self.write_field_numbers(p)),
                call("oneof_enums", |p| {
                    for oneof in &self.oneofs {
                        oneof.write_enum(p);
                    }
                }),
                call("message_comments", |p| {
                    let comments = &self.context.comments;
                    comments.write(p, &self.message.path, CommentStyle::Multiline);
                }),
                sub("deprecated_attribute", &self.deprecated_attribute).with_suffix(";"),
                call("properties", |p| self.write_properties(p)),
                call("well_known_type_note", |p| {
                    self.write_well_known_type_note(p);
                }),
            ],
            r#"
              #pragma mark - $classname$

              $field_numbers$
              $oneof_enums$
              $message_comments$
              $deprecated_attribute$;
              GPB_FINAL @interface $classname$ : GPBMessage

              $properties$
              $well_known_type_note$
              @end
            "#,
        );
        p.emit(vec![], "\n");
        for field in &self.fields {
            field.write_function_declarations(p);
        }
        if self.has_oneofs() {
            for oneof in &self.oneofs {
                oneof.write_clear_function_declaration(p);
            }
            p.emit(vec![], "\n");
        }
        if !self.extensions.is_empty() {
            self.write_extension_declarations(p);
        }
        p.pop_variables();
    }

    fn write_field_numbers(&self, p: &mut Printer) {
        if self.fields.is_empty() {
            return;
        }
        p.emit(
            vec![call("values", |p| {
                for field in self.fields_by_number() {
                    field.write_number_constant(p);
                }
            })],
            r#"
              typedef GPB_ENUM($classname$_FieldNumber) {
                $values$,
              };
            "#,
        );
        p.emit(vec![], "\n");
    }

    /// Writes the properties for fields. The property for a oneof comes
    /// before its first field.
    fn write_properties(&self, p: &mut Printer) {
        let mut seen = HashSet::new();
        for field in &self.fields {
            if let Some(oneof) = field.oneof().filter(|id| seen.insert(*id)) {
                self.oneofs[self.context.pool[oneof].index].write_property(p);
            }
            field.write_property(p);
        }
    }

    fn write_well_known_type_note(&self, p: &mut Printer) {
        let types = [
            "google.protobuf.Any",
            "google.protobuf.Duration",
            "google.protobuf.Timestamp",
        ];
        let file = &self.context.pool[self.message.file];
        if !has_well_known_type_methods(&file.name)
            || !types.contains(&self.message.full_name.as_str())
        {
            return;
        }
        p.emit(
            vec![],
            r#"
              // NOTE: There are some Objective-C specific methods/properties in
              // GPBWellKnownTypes.h that will likely be useful.
            "#,
        );
        p.emit(vec![], "\n");
    }

    fn write_extension_declarations(&self, p: &mut Printer) {
        let options = self.context.options;
        if options.has_function_extensions() {
            p.emit(vec![], "#pragma mark - $classname$ Extensions\n");
            for extension in &self.extensions {
                extension.write_function_declaration(p);
            }
            p.emit(vec![], "\n");
        }
        if options.has_class_based_extensions() {
            p.emit(
                vec![call("extension_methods", |p| {
                    for extension in &self.extensions {
                        extension.write_method_declaration(p);
                    }
                })],
                r#"
                  @interface $classname$ (DynamicMethods)

                  $extension_methods$
                  @end
                "#,
            );
            p.emit(vec![], "\n");
        }
    }

    /// Writes the implementation. Needs the variables of the file.
    pub fn write_source(&self, p: &mut Printer, file_description: &str) {
        let has_default = self.fields.iter().any(FieldGenerator::has_nonzero_default);
        let description_type = match has_default {
            true => "GPBMessageFieldDescriptionWithDefault",
            false => "GPBMessageFieldDescription",
        };
        let (fields, field_count) = match self.fields.is_empty() {
            true => ("NULL", "0".to_string()),
            false => (
                "fields",
                format!("(uint32_t)(sizeof(fields) / sizeof({description_type}))"),
            ),
        };
        p.emit(
            vec![
                sub("classname", &self.class),
                call("clang_diagnostic_push", |p| {
                    if !self.deprecated_attribute.is_empty() {
                        p.emit(
                            vec![],
                            r#"
                              #pragma clang diagnostic push
                              #pragma clang diagnostic ignored "-Wdeprecated-implementations"
                            "#,
                        );
                        p.emit(vec![], "\n");
                    }
                }),
                call("clang_diagnostic_pop", |p| {
                    if !self.deprecated_attribute.is_empty() {
                        p.emit(vec![], "#pragma clang diagnostic pop\n\n");
                    }
                }),
                call("property_implementation", |p| {
                    for oneof in &self.oneofs {
                        oneof.write_property_implementation(p);
                    }
                    for field in &self.fields {
                        field.write_property_implementation(p);
                    }
                }),
                sub("sizeof_has_storage", self.has_storage_size),
                call("storage_fields", |p| self.write_storage(p)),
                call("descriptor_startup", |p| self.write_startup(p)),
                call("field_descriptions", |p| {
                    self.write_field_descriptions(p, description_type, has_default);
                }),
                sub("message_name", &self.message.name),
                sub("class_reference", class_reference(&self.class)),
                sub("file_description", file_description),
                sub("fields", fields),
                sub("field_count", field_count),
                sub("init_flags", self.initialization_flags(has_default)),
                call("oneof_support", |p| {
                    if self.has_oneofs() {
                        self.write_oneof_setup(p);
                    }
                }),
                call("text_format_support", |p| {
                    if !self.decode_data.is_empty() {
                        self.write_text_format_setup(p);
                    }
                }),
                call("extension_range_support", |p| {
                    self.write_extension_range_setup(p);
                }),
                call("containing_type_support", |p| {
                    if let Some(class) = self.containing_class() {
                        p.emit(
                            vec![sub("class_reference", class_reference(&class))],
                            "[localDescriptor setupContainingMessageClass:$class_reference$];\n",
                        );
                    }
                }),
            ],
            r#"
              #pragma mark - $classname$

              $clang_diagnostic_push$;
              @implementation $classname$

              $property_implementation$

              typedef struct $classname$__storage_ {
                uint32_t _has_storage_[$sizeof_has_storage$];
                $storage_fields$,
              } $classname$__storage_;

              // This method is threadsafe because it is initially called
              // in +initialize for each subclass.
              + (GPBDescriptor *)descriptor {
                static GPBDescriptor *descriptor = nil;
                if (!descriptor) {
                  $descriptor_startup$;
                  $field_descriptions$;
                  GPBDescriptor *localDescriptor =
                      [GPBDescriptor allocDescriptorForClass:$class_reference$
                                                 messageName:@"$message_name$"
                                              runtimeSupport:&$google_protobuf_runtime_support$
                                             fileDescription:&$file_description$
                                                      fields:$fields$
                                                  fieldCount:$field_count$
                                                 storageSize:sizeof($classname$__storage_)
                                                       flags:$init_flags$];
                  $oneof_support$;
                  $text_format_support$;
                  $extension_range_support$;
                  $containing_type_support$;
                  #if defined(DEBUG) && DEBUG
                    NSAssert(descriptor == nil, @"Startup recursed!");
                  #endif  // DEBUG
                  descriptor = localDescriptor;
                }
                return descriptor;
              }

              @end

              $clang_diagnostic_pop$;
            "#,
        );
        for field in &self.fields {
            field.write_function_implementations(p);
        }
        for oneof in &self.oneofs {
            oneof.write_clear_function(p);
        }
    }

    fn initialization_flags(&self, has_default: bool) -> String {
        let mut flags = Vec::new();
        if has_default {
            flags.push("GPBDescriptorInitializationFlag_FieldsWithDefault");
        }
        let options = self.message.settings.options.as_ref();
        if options.and_then(|options| options.message_set_wire_format) == Some(true) {
            flags.push("GPBDescriptorInitializationFlag_WireFormat");
        }
        flags_expression(
            "GPBDescriptorInitializationFlags",
            "GPBDescriptorInitializationFlag_None",
            &flags,
        )
    }

    fn write_storage(&self, p: &mut Printer) {
        let mut fields: Vec<_> = self.fields.iter().collect();
        fields.sort_by_key(|field| (storage_group(field.field), field.field.number));
        for field in fields {
            field.write_storage(p);
        }
    }

    fn write_startup(&self, p: &mut Printer) {
        if self.extensions.is_empty() || !self.context.options.has_class_based_extensions() {
            return;
        }
        p.emit(
            vec![],
            r#"
              // Start up the root class to support the scoped extensions.
              __unused Class rootStartup = [$root_class_name$ class];
            "#,
        );
    }

    fn write_field_descriptions(&self, p: &mut Printer, item_type: &str, has_default: bool) {
        if self.fields.is_empty() {
            return;
        }
        p.emit(
            vec![
                sub("type", item_type),
                call("descriptions", |p| {
                    for field in self.fields_by_number() {
                        field.write_description(p, has_default);
                    }
                }),
            ],
            r#"
              static $type$ fields[] = {
                $descriptions$,
              };
            "#,
        );
    }

    fn write_oneof_setup(&self, p: &mut Printer) {
        // Negative numbers mark oneofs.
        let first_index = self.has_storage_size - self.oneofs.len();
        p.emit(
            vec![
                sub("first_index", format!("-{first_index}")),
                call("names", |p| {
                    for oneof in &self.oneofs {
                        p.emit(vec![sub("name", &oneof.name)], "\"$name$\",\n");
                    }
                }),
            ],
            r#"
              static const char *oneofs[] = {
                $names$,
              };
              [localDescriptor setupOneofs:oneofs
                                     count:(uint32_t)(sizeof(oneofs) / sizeof(char*))
                             firstHasIndex:$first_index$];
            "#,
        );
    }

    fn write_text_format_setup(&self, p: &mut Printer) {
        p.emit(
            vec![call("data", |p| {
                write_string_literals(p, &self.decode_data.to_bytes());
            })],
            r#"
              #if !GPBOBJC_SKIP_MESSAGE_TEXTFORMAT_EXTRAS
                static const char *extraTextFormatInfo =
                  $data$
                [localDescriptor setupExtraTextInfo:extraTextFormatInfo];
              #endif  // !GPBOBJC_SKIP_MESSAGE_TEXTFORMAT_EXTRAS
            "#,
        );
    }

    fn write_extension_range_setup(&self, p: &mut Printer) {
        let ranges = merged_extension_ranges(self.message);
        if ranges.is_empty() {
            return;
        }
        p.emit(
            vec![call("ranges", |p| {
                for (start, end) in &ranges {
                    p.emit(
                        vec![sub("start", start), sub("end", end)],
                        "{ .start = $start$, .end = $end$ },\n",
                    );
                }
            })],
            r#"
              static const GPBExtensionRange ranges[] = {
                $ranges$,
              };
              [localDescriptor setupExtensionRanges:ranges
                                              count:(uint32_t)(sizeof(ranges) / sizeof(GPBExtensionRange))];
            "#,
        );
    }
}

/// Whether the runtime library adds methods to a type of the file.
pub fn has_well_known_type_methods(file: &str) -> bool {
    [
        "google/protobuf/any.proto",
        "google/protobuf/duration.proto",
        "google/protobuf/timestamp.proto",
    ]
    .contains(&file)
}
