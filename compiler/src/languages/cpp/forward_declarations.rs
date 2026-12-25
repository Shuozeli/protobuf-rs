//! Declarations of the types that a header uses.

use std::collections::{BTreeMap, HashSet};

use crate::analyzer::pool::{DescriptorPool, Element, EnumId, FileId, MessageId};
use crate::generator::{sub, Printer};

use crate::languages::cpp::context::Context;
use crate::languages::cpp::file::FileGenerator;
use crate::languages::cpp::namespace::NamespaceOpener;

/// Types of one namespace, by the name of their class.
#[derive(Default)]
struct Declarations {
    messages: BTreeMap<String, MessageId>,
    enums: BTreeMap<String, EnumId>,
}

fn is_deprecated(context: &Context, id: EnumId) -> bool {
    let options = context.pool[id].settings.options.as_ref();
    options.is_some_and(|options| options.deprecated == Some(true))
}

impl Declarations {
    fn write(&self, context: &Context, p: &mut Printer) {
        for (name, id) in &self.enums {
            let deprecated = if is_deprecated(context, *id) {
                "[[deprecated]]"
            } else {
                ""
            };
            p.emit(
                vec![
                    sub("enum", name).annotated_as(context.annotation(Element::Enum(*id), None)),
                    sub("DEPRECATED", deprecated),
                ],
                r#"
                enum $DEPRECATED $$enum$ : int;
                $dllexport_decl $extern const uint32_t $enum$_internal_data_[];
                "#,
            );
        }
        for (name, id) in &self.messages {
            let file = context.pool[*id].file;
            let is_mutable = context.declares_file_descriptor(file);
            p.emit(
                vec![
                    sub("class", name)
                        .annotated_as(context.annotation(Element::Message(*id), None)),
                    sub("globals_type", context.globals_type(*id)),
                    sub("globals_name", context.globals_name(*id)),
                    sub("const", if is_mutable { "" } else { "const" }),
                ],
                r#"
                class $class$;
                struct $globals_type$;
                $dllexport_decl $extern $const $$globals_type$ $globals_name$;
                "#,
            );
        }
    }

    fn write_enum_traits(&self, context: &Context, p: &mut Printer) {
        for id in self.enums.values() {
            let (start, stop) = if is_deprecated(context, *id) {
                (
                    "PROTOBUF_IGNORE_DEPRECATION_START",
                    "PROTOBUF_IGNORE_DEPRECATION_STOP",
                )
            } else {
                ("", "")
            };
            p.emit(
                vec![
                    sub("enum", context.qualified_enum_name(*id)),
                    sub("IGNORE_DEPRECATION_START", start),
                    sub("IGNORE_DEPRECATION_STOP", stop),
                ],
                r#"
                $IGNORE_DEPRECATION_START$
                template <>
                internal::EnumTraitsT<$enum$_internal_data_>
                    internal::EnumTraitsImpl::value<$enum$>;
                $IGNORE_DEPRECATION_STOP$
                "#,
            );
        }
    }
}

fn add_public_imports(pool: &DescriptorPool, file: FileId, found: &mut HashSet<FileId>) {
    for index in &pool[file].public_dependencies {
        let dependency = pool[file].dependencies[*index as usize];
        if found.insert(dependency) {
            add_public_imports(pool, dependency, found);
        }
    }
}

/// The declarations by namespace.
fn collect(generator: &FileGenerator) -> BTreeMap<String, Declarations> {
    let (context, file) = (generator.context, generator.file);
    let pool = context.pool;
    let own_messages = context.messages_in_file(file);
    let mut enums = Vec::new();
    let mut messages = own_messages;
    if context.options.proto_header {
        for field in context.fields_and_extensions(file) {
            messages.extend(pool[field].containing_type);
            messages.extend(pool[field].message_type);
            enums.extend(pool[field].enum_type);
        }
        let services = pool[file].services.iter();
        for method in services.flat_map(|service| &pool[*service].methods) {
            messages.extend(pool[*method].input_type);
            messages.extend(pool[*method].output_type);
        }
    }

    let elements = pool.elements(file).into_iter();
    enums.extend(elements.filter_map(|element| match element {
        Element::Enum(id) => Some(id),
        _ => None,
    }));

    let mut included = HashSet::new();
    add_public_imports(pool, file, &mut included);
    let mut declarations: BTreeMap<String, Declarations> = BTreeMap::new();
    for id in messages {
        let file = pool[id].file;
        if !included.contains(&file) && context.generates_class(id) {
            let group = declarations.entry(context.namespace(file)).or_default();
            // Of two messages with the same class name, the first one counts.
            let name = context.class_name(id);
            group.messages.entry(name).or_insert(id);
        }
    }
    for id in enums {
        let file = pool[id].file;
        if !included.contains(&file) {
            let group = declarations.entry(context.namespace(file)).or_default();
            group.enums.entry(context.enum_name(id)).or_insert(id);
        }
    }
    declarations
}

pub fn write_forward_declarations(generator: &FileGenerator, p: &mut Printer) {
    let context = generator.context;
    let declarations = collect(generator);
    let mut namespace = NamespaceOpener::default();
    for (name, group) in &declarations {
        namespace.change_to(p, name);
        group.write(context, p);
    }
    namespace.change_to(p, "::google::protobuf");
    for group in declarations.values() {
        group.write_enum_traits(context, p);
    }
    for extension in &generator.extensions {
        extension.write_feature_defaults(p);
    }
    if context.declares_file_descriptor(generator.file) {
        namespace.change_to(p, "::google::protobuf::internal");
        p.emit(
            vec![],
            r#"
            #if !defined(PROTOBUF_CONSTINIT_DEFAULT_INSTANCES)
            PROTOBUF_EXPORT void InitializeFileDescriptorDefaultInstancesSlow();
            #endif  // !defined(PROTOBUF_CONSTINIT_DEFAULT_INSTANCES)
            "#,
        );
    }
    namespace.close(p);
}
