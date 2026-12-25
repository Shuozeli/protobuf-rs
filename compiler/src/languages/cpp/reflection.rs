//! The tables that describe a file to the runtime.

use crate::analyzer::strip_source_retention_options;
use crate::generator::number_format::c_escape;
use crate::generator::{call, sub, Printer};
use crate::schema::DescriptorMessage;

use crate::languages::cpp::file::FileGenerator;
use crate::languages::cpp::namespace::NamespaceOpener;

/// Some compilers have a limit for the size of a string literal.
const LONGEST_LITERAL: usize = 65535;

fn write_bytes(p: &mut Printer, bytes: &[u8]) {
    if bytes.len() <= LONGEST_LITERAL {
        for chunk in bytes.chunks(40) {
            let text = c_escape(chunk).replace('?', "\\?");
            p.emit(
                vec![sub("text", text)],
                r#"
                "$text$"
                "#,
            );
        }
        return;
    }
    for chunk in bytes.chunks(25) {
        let characters = chunk
            .iter()
            .map(|byte| format!("'{}', ", c_escape(&[*byte])));
        p.emit(
            vec![sub("line", characters.collect::<String>())],
            r#"
            $line$
            "#,
        );
    }
}

impl FileGenerator<'_> {
    pub(crate) fn write_reflection(&self, p: &mut Printer) {
        if self.enums.is_empty() {
            p.emit(
                vec![],
                r#"
                static constexpr const ::_pb::EnumDescriptor* $nonnull$* $nullable$
                    $file_level_enum_descriptors$ = nullptr;
                "#,
            );
        } else {
            p.emit(
                vec![sub("len", self.enums.len())],
                r#"
                static const ::_pb::EnumDescriptor* $nonnull$
                    $file_level_enum_descriptors$[$len$];
                "#,
            );
        }
        if self.has_generic_services() {
            p.emit(
                vec![sub("len", self.services.len())],
                r#"
                static const ::_pb::ServiceDescriptor* $nonnull$
                    $file_level_service_descriptors$[$len$];
                "#,
            );
        } else {
            p.emit(
                vec![],
                r#"
                static constexpr const ::_pb::ServiceDescriptor* $nonnull$* $nullable$
                    $file_level_service_descriptors$ = nullptr;
                "#,
            );
        }
        self.write_message_tables(p);
        self.write_descriptor_table(p);
        if self.context.declares_file_descriptor(self.file) {
            self.write_slow_initializer(p);
        }
    }

    fn write_message_tables(&self, p: &mut Printer) {
        if self.messages.is_empty() {
            p.emit(
                vec![],
                r#"
                const ::uint32_t $tablename$::offsets[1] = {};
                static constexpr ::_pbi::MigrationSchema* $nullable$ schemas = nullptr;
                static constexpr ::_pbi::MessageGlobalsBase* $nonnull$ const* $nullable$
                    file_message_globals = nullptr;
                "#,
            );
            return;
        }
        let mut counts = Vec::new();
        let write_offsets = |p: &mut Printer| {
            for message in &self.messages {
                counts.push(message.write_offsets(p));
            }
        };
        p.emit(
            vec![call("offsets", write_offsets)],
            r#"
            const ::uint32_t
                $tablename$::offsets[] ABSL_ATTRIBUTE_SECTION_VARIABLE(
                    protodesc_cold) = {
                    $offsets$,
            };
            "#,
        );
        p.print_raw("\n");
        let write_schemas = |p: &mut Printer| {
            let mut offset = 0;
            for (message, count) in self.messages.iter().zip(&counts) {
                message.write_schema(p, offset);
                offset += count;
            }
        };
        p.emit(
            vec![call("schemas", write_schemas)],
            r#"
            static const ::_pbi::MigrationSchema
                schemas[] ABSL_ATTRIBUTE_SECTION_VARIABLE(protodesc_cold) = {
                    $schemas$,
            };
            "#,
        );
        let write_globals = |p: &mut Printer| {
            for message in &self.messages {
                let name = self.context.qualified_class_name(message.id());
                p.emit(
                    vec![sub("class", name)],
                    r#"
                    &$class$_globals_,
                    "#,
                );
            }
        };
        p.emit(
            vec![call("globals", write_globals)],
            r#"
            static const ::_pbi::MessageGlobalsBase* $nonnull$ const
                file_message_globals[] = {
                    $globals$,
            };
            "#,
        );
    }

    fn write_descriptor_table(&self, p: &mut Printer) {
        let (context, pool) = (self.context, self.context.pool);
        let is_stripped = context.options.strip_nonfunctional_code;
        let mut proto = pool.file_proto(self.file);
        strip_source_retention_options(pool, &mut proto);
        let bytes = if is_stripped {
            Vec::new()
        } else {
            proto.to_bytes()
        };
        let name = context.unique_name("descriptor_table_protodef", self.file);
        let write_proto = |p: &mut Printer| {
            if is_stripped {
                p.emit(vec![], "\"\"");
            } else {
                write_bytes(p, &bytes);
            }
        };
        p.emit(
            vec![
                sub("desc_name", &name),
                call("encoded_file_proto", write_proto),
            ],
            r#"
            const char $desc_name$[] ABSL_ATTRIBUTE_SECTION_VARIABLE(
                protodesc_cold) = {
                $encoded_file_proto$,
            };
            "#,
        );

        let mut dependencies = context.used_dependencies(self.file);
        dependencies.sort_by_key(|id| &pool[*id].name);
        dependencies.dedup();
        let table = context.descriptor_table(self.file);
        let mut dependency_table = "nullptr".to_string();
        if !dependencies.is_empty() {
            dependency_table = format!("{table}_deps");
            let write_dependencies = |p: &mut Printer| {
                for dependency in &dependencies {
                    p.emit(
                        vec![sub("name", context.descriptor_table(*dependency))],
                        r#"
                        &::$name$,
                        "#,
                    );
                }
            };
            p.emit(
                vec![
                    sub("len", dependencies.len()),
                    call("deps", write_dependencies),
                ],
                r#"
                static const ::_pbi::DescriptorTable* $nonnull$ const
                    $desc_table$_deps[$len$] = {
                        $deps$,
                };
                "#,
            );
        }
        p.emit(
            vec![
                sub("eager", false),
                sub("file_proto_len", bytes.len()),
                sub("proto_name", &name),
                sub("deps_ptr", dependency_table),
                sub("num_deps", dependencies.len()),
                sub("num_msgs", self.messages.len()),
            ],
            r#"
            static ::absl::once_flag $desc_table$_once;
            PROTOBUF_CONSTINIT const ::_pbi::DescriptorTable $desc_table$ = {
                false,
                $eager$,
                $file_proto_len$,
                $proto_name$,
                "$filename$",
                &$desc_table$_once,
                $deps_ptr$,
                $num_deps$,
                $num_msgs$,
                schemas,
                file_message_globals,
                $tablename$::offsets,
                $file_level_enum_descriptors$,
                $file_level_service_descriptors$,
            };
            "#,
        );
    }

    /// Lets the runtime build the messages it needs to register other files.
    fn write_slow_initializer(&self, p: &mut Printer) {
        let messages = self.messages.iter();
        let names = messages.map(|m| format!("{}.Init();", self.context.globals_name(m.id())));
        let initializers: Vec<String> = names.collect();
        let mut namespace = NamespaceOpener::default();
        namespace.change_to(p, "::google::protobuf::internal");
        p.emit(
            vec![
                sub(
                    "dummy",
                    self.context.unique_name("dynamic_init_dummy", self.file),
                ),
                sub("initializers", initializers.join("\n")),
            ],
            r#"
            #if !defined(PROTOBUF_CONSTINIT_DEFAULT_INSTANCES)
            PROTOBUF_EXPORT void InitializeFileDescriptorDefaultInstancesSlow() {
              $initializers$;
            }
            PROTOBUF_ATTRIBUTE_INIT_PRIORITY1
            static ::std::true_type $dummy${
                (InitializeFileDescriptorDefaultInstances(), ::std::true_type{})};
            #endif  // !defined(PROTOBUF_CONSTINIT_DEFAULT_INSTANCES)
            "#,
        );
        namespace.close(p);
    }
}
