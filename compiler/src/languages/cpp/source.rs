//! The outline of the source files.

use std::collections::BTreeMap;

use crate::analyzer::pool::{FieldId, MessageId};
use crate::generator::{call, sub, Printer};

use crate::languages::cpp::extension::ExtensionGenerator;
use crate::languages::cpp::file::FileGenerator;
use crate::languages::cpp::includes::{include, write_source_includes};
use crate::languages::cpp::namespace::NamespaceOpener;

fn write_prelude(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
        PROTOBUF_PRAGMA_INIT_SEG
        namespace _pb = $pb$;
        namespace _pbi = $pbi$;
        namespace _fl = $pbi$::field_layout;
#if defined(PROTOBUF_CUSTOM_VTABLE)
#define PROTOBUF_NO_CUSTOM_VTABLE_INLINE
#else
#define PROTOBUF_NO_CUSTOM_VTABLE_INLINE PROTOBUF_ALWAYS_INLINE
#endif
        "#,
    );
}

/// Files that are used before there are static initializers.
const LAZILY_INITIALIZED_FILES: &[&str] = &[
    "google/protobuf/cpp_features.proto",
    "google/protobuf/cpp_file_options.proto",
    "google/protobuf/json_enumvalue_options.proto",
    "google/protobuf/internal_options.proto",
    "google/protobuf/descriptor.proto",
];

/// There is nothing in it, but `protoc` still writes it.
fn write_empty_runtime_namespace(p: &mut Printer) {
    let mut namespace = NamespaceOpener::default();
    namespace.change_to(p, "::google::protobuf");
    namespace.close(p);
}

impl FileGenerator<'_> {
    fn is_lazily_initialized(&self) -> bool {
        LAZILY_INITIALIZED_FILES.contains(&self.context.pool[self.file].name.as_str())
    }

    /// Turns off a warning that `google.protobuf.Any` would cause.
    fn write_without_warning(&self, p: &mut Printer, write: impl FnOnce(&mut Printer)) {
        if !self.context.is_any_file(self.file) {
            write(p);
            return;
        }
        p.emit(
            vec![],
            r#"
            #if defined(__llvm__)
            #pragma clang diagnostic push
            #pragma clang diagnostic ignored "-Wuninitialized"
            #endif  // __llvm__
            "#,
        );
        write(p);
        p.emit(
            vec![],
            r#"
            #if defined(__llvm__)
            #pragma clang diagnostic pop
            #endif  // __llvm__
            "#,
        );
    }

    /// Runs a function with the namespace of the file open.
    fn write_in_namespace(&self, p: &mut Printer, write: impl FnOnce(&mut Printer)) {
        let mut namespace = NamespaceOpener::default();
        namespace.change_to(p, &self.context.namespace(self.file));
        write(p);
        namespace.close(p);
    }

    /// Declares the messages that fields refer to weakly.
    fn write_weak_declarations(&self, p: &mut Printer, fields: &[FieldId]) {
        let (context, pool) = (self.context, self.context.pool);
        let weak = fields.iter().filter(|id| context.is_implicit_weak(**id));
        let messages = weak.filter_map(|id| pool[*id].message_type);
        let messages: BTreeMap<&str, MessageId> = messages
            .map(|id| (pool[id].full_name.as_str(), id))
            .collect();
        let mut namespace = NamespaceOpener::default();
        for id in messages.values() {
            namespace.change_to(p, &context.namespace(pool[*id].file));
            p.emit(
                vec![sub("ptr", format!("{}ptr_", context.globals_name(*id)))],
                r#"
                PROTOBUF_CONSTINIT __attribute__((weak)) const void* $ptr$ =
                    &::_pbi::implicit_weak_message_globals;
                "#,
            );
        }
        namespace.close(p);
    }

    /// Writes the file with everything that belongs to one message.
    pub fn write_message_source(&self, index: usize, p: &mut Printer) {
        let message = &self.messages[index];
        write_source_includes(self, p);
        write_prelude(p);
        self.write_without_warning(p, |p| {
            let fields = self.context.message_fields_and_extensions(message.id());
            self.write_weak_declarations(p, &fields);
            self.write_in_namespace(p, |p| {
                p.emit(
                    vec![
                        call("defaults", |p| message.write_default_instance(p)),
                        call("class_methods", |p| message.write_class_methods(p)),
                    ],
                    r#"
                    $defaults$;

                    $class_methods$;

                    // @@protoc_insertion_point(namespace_scope)
                    "#,
                );
            });
            write_empty_runtime_namespace(p);
        });
        p.emit(
            vec![],
            r#"
            // @@protoc_insertion_point(global_scope)
            "#,
        );
    }

    /// Writes the file with everything that belongs to one extension.
    pub fn write_extension_source(&self, index: usize, p: &mut Printer) {
        let extension = &self.extensions[index];
        write_source_includes(self, p);
        write_prelude(p);
        self.write_in_namespace(p, |p| {
            extension.write_definition(p);
            self.write_static_initializer(p, std::slice::from_ref(extension));
        });
    }

    /// Writes the file with what does not belong to a message or extension.
    pub fn write_global_source(&self, p: &mut Printer) {
        write_source_includes(self, p);
        write_prelude(p);
        if self.has_descriptor_methods() {
            self.write_reflection(p);
        }
        self.write_in_namespace(p, |p| self.write_enum_methods(p));
    }

    fn write_enum_methods(&self, p: &mut Printer) {
        for (index, generator) in self.enums.iter().enumerate() {
            generator.write_methods(index, p);
        }
    }

    /// Registers the file and its extensions with the runtime.
    fn write_static_initializer(&self, p: &mut Printer, extensions: &[ExtensionGenerator]) {
        let has_table = self.has_descriptor_methods();
        if !has_table && extensions.is_empty() {
            return;
        }
        let write_expressions = |p: &mut Printer| {
            if has_table {
                p.emit(
                    vec![],
                    r#"
                    ::_pbi::AddDescriptors(&$desc_table$),
                    "#,
                );
            }
            for extension in extensions {
                extension.write_registration(p);
            }
        };
        p.emit(
            vec![sub("priority", 2), call("expr", write_expressions)],
            r#"
            PROTOBUF_ATTRIBUTE_INIT_PRIORITY$priority$ static ::std::false_type
                _static_init$priority$_ [[maybe_unused]] =
                    ($expr$, ::std::false_type{});
            "#,
        );
    }

    /// Writes the whole `.pb.cc` file.
    pub fn write_source(&self, p: &mut Printer) {
        let context = self.context;
        p.emit(
            vec![],
            r#"
            // clang-format off
            "#,
        );
        write_source_includes(self, p);
        write_prelude(p);
        self.write_weak_declarations(p, &context.fields_and_extensions(self.file));
        if self.has_descriptor_methods() && !self.messages.is_empty() {
            self.write_reflection_data(p);
        }
        self.write_without_warning(p, |p| {
            self.write_in_namespace(p, |p| {
                for index in &self.sorted_messages {
                    self.messages[*index].write_default_instance(p);
                }
            });
            if self.has_descriptor_methods() {
                self.write_reflection(p);
            }
            self.write_in_namespace(p, |p| self.write_definitions(p));
            write_empty_runtime_namespace(p);
            p.emit(
                vec![],
                r#"
                // @@protoc_insertion_point(global_scope)
                "#,
            );
        });
        if !self.is_lazily_initialized() {
            self.write_static_initializer(p, &self.extensions);
        }
        include(p, "port_undef.inc");
        p.emit(
            vec![],
            r#"
            // clang-format on
            "#,
        );
    }

    fn write_definitions(&self, p: &mut Printer) {
        self.write_enum_methods(p);
        for message in &self.messages {
            p.emit(
                vec![],
                r#"
                $hrule_thick$
                "#,
            );
            message.write_class_methods(p);
        }
        if self.has_generic_services() {
            for service in &self.services {
                p.emit(
                    vec![],
                    r#"
                    $hrule_thick$
                    "#,
                );
                service.write_implementation(p);
            }
        }
        for extension in &self.extensions {
            extension.write_definition(p);
        }
        p.emit(
            vec![],
            r#"
            // @@protoc_insertion_point(namespace_scope)
            "#,
        );
    }

    fn write_reflection_data(&self, p: &mut Printer) {
        let write_messages = |p: &mut Printer| {
            for message in &self.messages {
                let has_tracker = self.context.has_tracker(message.id());
                let write_tracker = |p: &mut Printer| {
                    if has_tracker {
                        // The spaces are those of the source of `protoc`.
                        let class = " ".repeat(37) + "$class$";
                        let access = "&::_pbi::PrivateAccess::TrackerOnGetMetadata<";
                        p.emit(vec![], &format!("{access}\n{class}>,"));
                    } else {
                        p.emit(vec![], "/* tracker*/ nullptr,");
                    }
                };
                let class = self.context.qualified_class_name(message.id());
                p.emit(
                    vec![
                        sub("class", class),
                        call("tracker_on_get_metadata", write_tracker),
                    ],
                    r#"
                    // $class$
                    {&::_pbi::kDescriptorMethods, &::$desc_table$, $tracker_on_get_metadata$},
                    "#,
                );
            }
        };
        p.emit(
            vec![call("reflection_data", write_messages)],
            r#"
            namespace {
            PROTOBUF_CONSTINIT ::google::protobuf::internal::ReflectionData
                file_reflection_data[] = {
                    $reflection_data$,
            };
            }  // namespace
            "#,
        );
    }
}
