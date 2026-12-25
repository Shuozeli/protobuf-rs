//! The class for a file, and the files for types with files of their own.

use crate::generator::{Output, Printer};

use crate::languages::java::context::Context;
use crate::languages::java::extension_registry::{used_extensions, UsedExtensions};
use crate::languages::java::extensions::{scope_class, write_registration, write_registrations_in};
use crate::languages::java::full::static_variables::StaticVariables;
use crate::languages::java::headers::{
    write_file_header, write_static_version_check, GENERATED_ANNOTATION,
};
use crate::languages::java::names::{extension_name, package_directory};
use crate::languages::java::template::Template;
use crate::languages::java::{full, lite, shared_code};

/// Estimated size of the code of a method from which on a new one is used.
/// Java does not allow more than 64 KB.
const MAX_METHOD_SIZE: usize = 1 << 15;

/// The parts of a file.
struct FileGenerator<'a> {
    context: &'a Context<'a>,
    package_directory: String,
    names: Vec<String>,
}

/// Writes all files for the file of the context. Returns their names.
pub fn write(cx: &Context, output: &mut Output) -> Vec<String> {
    let mut generator = FileGenerator {
        context: cx,
        package_directory: package_directory(cx.classes.package(cx.file)),
        names: Vec::new(),
    };
    let class = cx.classes.file_class(cx.file);
    generator.add(&class, output, |p| write_file_class(cx, &class, p));
    generator.add_types(output);
    generator.names
}

fn has_services(cx: &Context) -> bool {
    let options = cx.pool[cx.file].settings.options.as_ref();
    let is_enabled = options.is_some_and(|options| options.java_generic_services == Some(true));
    is_enabled && !cx.options.enforce_lite
}

impl FileGenerator<'_> {
    fn add(&mut self, class: &str, output: &mut Output, write: impl FnOnce(&mut Printer)) {
        let mut printer = Printer::new();
        write_file_header(self.context, self.context.file, &mut printer);
        write(&mut printer);
        let name = format!("{}{class}.java", self.package_directory);
        output.add(name.as_str(), printer.into_string());
        self.names.push(name);
    }

    fn add_types(&mut self, output: &mut Output) {
        let cx = self.context;
        let file = &cx.pool[cx.file];
        for id in &file.enums {
            if cx.classes.enum_has_own_file(*id) {
                self.add(&cx.pool[*id].name, output, |p| {
                    if cx.options.enforce_lite {
                        lite::enums::write(cx, *id, p);
                    } else {
                        full::enums::write(cx, *id, p);
                    }
                });
            }
        }
        for id in &file.messages {
            if !cx.classes.message_has_own_file(*id) {
                continue;
            }
            let class = &cx.pool[*id].name;
            let interface = format!("{class}OrBuilder");
            if cx.options.enforce_lite {
                let message = lite::message::MessageGenerator::new(cx, *id);
                self.add(&interface, output, |p| message.write_interface(p));
                self.add(class, output, |p| message.write_class(p));
            } else {
                let message = full::message::MessageGenerator::new(cx, *id);
                self.add(&interface, output, |p| message.write_interface(p));
                self.add(class, output, |p| message.write_class(p));
            }
        }
        if !has_services(cx) {
            return;
        }
        for id in &file.services {
            if cx.classes.service_has_own_file(*id) {
                let class = &cx.pool[*id].name;
                self.add(class, output, |p| full::service::write(cx, *id, p));
            }
        }
    }
}

fn write_file_class(cx: &Context, class: &str, p: &mut Printer) {
    let file = &cx.pool[cx.file];
    let is_lite = cx.options.enforce_lite;
    let options = file.settings.options.as_ref();
    let is_deprecated = options.and_then(|options| options.deprecated);
    p.write(GENERATED_ANNOTATION);
    p.write_with(
        &[
            ("deprecation", Context::deprecation(is_deprecated)),
            ("classname", class),
            (
                "extends",
                if is_lite {
                    ""
                } else {
                    "extends com.google.protobuf.GeneratedFile "
                },
            ),
        ],
        r"
            $deprecation$public final class $classname$ $extends${
              private $classname$() {}
        ",
    );
    p.with_indent(|p| {
        if !is_lite {
            write_static_version_check(class, p);
        }
        write_registration_method(cx, p);
        write_nested_types(cx, p);
        if is_lite {
            p.write("\nstatic {\n}\n");
        } else {
            StaticVariables::new(cx).write_declarations(p);
            p.write("\n");
            write_descriptor_initialization(cx, p);
        }
        p.write("\n// @@protoc_insertion_point(outer_class_scope)\n");
    });
    p.write("}\n");
}

fn write_registration_method(cx: &Context, p: &mut Printer) {
    let file = &cx.pool[cx.file];
    p.write(
        r"
            public static void registerAllExtensions(
                com.google.protobuf.ExtensionRegistryLite registry) {
        ",
    );
    p.with_indent(|p| {
        for id in &file.extensions {
            write_registration(cx, *id, p);
        }
        for id in &file.messages {
            write_registrations_in(cx, *id, p);
        }
    });
    p.write("}\n");
    if !cx.options.enforce_lite {
        p.write(
            r"

                public static void registerAllExtensions(
                    com.google.protobuf.ExtensionRegistry registry) {
                  registerAllExtensions(
                      (com.google.protobuf.ExtensionRegistryLite) registry);
                }
            ",
        );
    }
}

fn write_nested_types(cx: &Context, p: &mut Printer) {
    let file = &cx.pool[cx.file];
    let is_lite = cx.options.enforce_lite;
    for id in &file.enums {
        if cx.classes.enum_has_own_file(*id) {
            continue;
        }
        if is_lite {
            lite::enums::write(cx, *id, p);
        } else {
            full::enums::write(cx, *id, p);
        }
    }
    for id in &file.messages {
        if cx.classes.message_has_own_file(*id) {
            continue;
        }
        if is_lite {
            let message = lite::message::MessageGenerator::new(cx, *id);
            message.write_interface(p);
            message.write_class(p);
        } else {
            let message = full::message::MessageGenerator::new(cx, *id);
            message.write_interface(p);
            message.write_class(p);
        }
    }
    if has_services(cx) {
        for id in &file.services {
            if !cx.classes.service_has_own_file(*id) {
                full::service::write(cx, *id, p);
            }
        }
    }
    for id in &file.extensions {
        if is_lite {
            lite::extension::write(cx, *id, p);
        } else {
            full::extension::write(cx, *id, p);
        }
    }
}

/// Splits code into several methods that call each other.
#[derive(Default)]
struct MethodSplitter {
    size: usize,
    count: usize,
    /// Whether the methods pass the extension registry on.
    has_registry: bool,
}

impl MethodSplitter {
    /// Has to be called after code of that estimated size.
    fn add(&mut self, size: usize, p: &mut Printer) {
        self.size += size;
        if self.size <= MAX_METHOD_SIZE {
            return;
        }
        self.size = 0;
        self.count += 1;
        let (argument, parameter) = if self.has_registry {
            (
                "registry",
                "\n    com.google.protobuf.ExtensionRegistry registry",
            )
        } else {
            ("", "")
        };
        let number = self.count.to_string();
        let variables = [
            ("number", number.as_str()),
            ("argument", argument),
            ("parameter", parameter),
        ];
        p.write_with(
            &variables,
            "_clinit_autosplit_dinit_$number$($argument$);\n",
        );
        p.outdent();
        p.write("}\n");
        p.write_with(
            &variables,
            "private static void _clinit_autosplit_dinit_$number$($parameter$) {\n",
        );
        p.indent();
    }
}

fn write_descriptor_initialization(cx: &Context, p: &mut Printer) {
    let file = &cx.pool[cx.file];
    p.write(
        r"
            public static com.google.protobuf.Descriptors.FileDescriptor
                getDescriptor() {
              return descriptor;
            }
            private static final com.google.protobuf.Descriptors.FileDescriptor
                descriptor;
            public static final class InternalDescriptors {
              public static final com.google.protobuf.Descriptors.FileDescriptor
                  descriptor;
              static {
        ",
    );
    p.with_indent(|p| p.with_indent(|p| shared_code::write_descriptor(cx, p)));
    p.write("  }\n}\n\nstatic {\n");
    p.indent();
    let class = cx.classes.file_class(cx.file);
    p.write_with(
        &[("class", &class)],
        "descriptor = $class$.InternalDescriptors.descriptor;\n",
    );
    let mut splitter = MethodSplitter::default();
    let variables = StaticVariables::new(cx);
    for id in &file.messages {
        let size = variables.write_initialization(*id, p);
        splitter.add(size, p);
    }
    for id in &file.extensions {
        full::extension::write_initialization(cx, *id, p);
        splitter.add(21, p);
    }
    p.write("descriptor.resolveAllFeaturesImmutable();\n");
    for dependency in &file.dependencies {
        // Files with features make a difference between editions and the
        // older syntax that has no effect.
        let name = cx.pool[*dependency].name.as_str();
        let is_feature_file = matches!(
            name,
            "google/protobuf/cpp_features.proto" | "google/protobuf/java_features.proto"
        );
        if !(cx.options.strip_nonfunctional_codegen && is_feature_file) {
            let class = cx.classes.file(*dependency);
            p.write_with(&[("class", &class)], "$class$.getDescriptor();\n");
        }
    }
    write_extension_registry(cx, &used_extensions(cx), splitter, p);
    p.outdent();
    p.write("}\n");
}

/// Writes code that parses the descriptor again, now with the extensions in
/// its options.
fn write_extension_registry(
    cx: &Context,
    extensions: &UsedExtensions,
    mut splitter: MethodSplitter,
    p: &mut Printer,
) {
    if extensions.is_empty() {
        return;
    }
    splitter.has_registry = true;
    p.write(
        r"
            com.google.protobuf.ExtensionRegistry registry =
                com.google.protobuf.ExtensionRegistry.newInstance();
        ",
    );
    for id in &extensions.required {
        write_registration(cx, *id, p);
        splitter.add(7, p);
    }
    for id in &extensions.optional {
        p.write_with(
            &[
                ("scope", &scope_class(cx, *id)),
                ("name", &extension_name(cx.pool, *id)),
            ],
            "addOptionalExtension(registry, \"$scope$\", \"$name$\");\n",
        );
        splitter.add(8, p);
    }
    p.write(
        r"
            com.google.protobuf.Descriptors.FileDescriptor
                .internalUpdateFileDescriptor(descriptor, registry);
        ",
    );
}
