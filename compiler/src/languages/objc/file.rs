//! Headers and sources for `.proto` files.

use crate::analyzer::pool::{DescriptorPool, FieldId, File, FileId, MessageId};
use crate::generator::{call, strip_proto, sub, Printer};
use crate::languages::objc::context::Context;
use crate::languages::objc::enumeration::EnumGenerator;
use crate::languages::objc::extension::{is_custom_option, ExtensionGenerator};
use crate::languages::objc::import_writer::ImportWriter;
use crate::languages::objc::message::{has_well_known_type_methods, MessageGenerator};
use crate::languages::objc::names::{is_bundled_file, Names};
use crate::languages::objc::options::ExtensionMode;
use crate::languages::objc::prefixes::prefix_option;
use std::collections::{BTreeSet, HashSet};
use std::rc::Rc;

/// Version of the generated code that the runtime library checks.
const VERSION: u32 = 40311;

/// What a source needs besides the code of the types.
#[derive(Default)]
struct SourceParts<'s> {
    ignored_warnings: Vec<&'s str>,
    system_headers: Vec<&'s str>,
    /// Files to import because of their extensions.
    extension_files: &'s [FileId],
}

/// Names for the file as a whole.
struct FileNames {
    root_class: String,
    unique_symbol: String,
    registry_function: String,
    description: String,
}

pub struct FileGenerator<'a> {
    context: &'a Context<'a>,
    id: FileId,
    file: &'a File,
    names: FileNames,
    is_bundled: bool,
    /// Files that cover all imports with extensions.
    extension_files: Vec<FileId>,
    enums: Vec<EnumGenerator<'a>>,
    messages: Vec<MessageGenerator<'a>>,
    /// Those outside of messages come first.
    extensions: Vec<Rc<ExtensionGenerator<'a>>>,
    outer_extension_count: usize,
}

impl<'a> FileGenerator<'a> {
    pub fn new(
        context: &'a Context<'a>,
        id: FileId,
        extension_files: Vec<FileId>,
    ) -> Result<Self, String> {
        let pool: &'a DescriptorPool = context.pool;
        let file = &pool[id];
        let names: &Names = context.names;
        let mut generator = Self {
            context,
            id,
            file,
            names: FileNames {
                root_class: names.root_class(id),
                unique_symbol: names.unique_symbol(id, ""),
                registry_function: names.unique_symbol(id, "Registry"),
                description: names.root_class(id) + "_FileDescription",
            },
            is_bundled: is_bundled_file(file),
            extension_files,
            enums: Vec::new(),
            messages: Vec::new(),
            extensions: Vec::new(),
            outer_extension_count: 0,
        };
        for id in &file.enums {
            generator.enums.push(EnumGenerator::new(context, *id)?);
        }
        generator.extensions = generator.extension_generators(&file.extensions);
        generator.outer_extension_count = generator.extensions.len();
        for id in &file.messages {
            generator.add_message(*id)?;
        }
        Ok(generator)
    }

    /// Generators for extensions that are not left out.
    fn extension_generators(&self, ids: &[FieldId]) -> Vec<Rc<ExtensionGenerator<'a>>> {
        let context = self.context;
        let strips = context.options.strip_custom_options;
        let ids = ids
            .iter()
            .filter(|id| !strips || !is_custom_option(context.pool, **id));
        ids.map(|id| Rc::new(ExtensionGenerator::new(context, *id)))
            .collect()
    }

    /// Adds a message and everything declared in it.
    fn add_message(&mut self, id: MessageId) -> Result<(), String> {
        let context = self.context;
        if context.pool.is_map_entry(id) {
            return Ok(());
        }
        let message = &context.pool[id];
        let extensions = self.extension_generators(&message.extensions);
        self.extensions.extend(extensions.iter().cloned());
        self.messages
            .push(MessageGenerator::new(context, id, extensions)?);
        for id in &message.enums {
            self.enums.push(EnumGenerator::new(context, *id)?);
        }
        for id in &message.nested {
            self.add_message(*id)?;
        }
        Ok(())
    }

    pub fn has_enums(&self) -> bool {
        !self.enums.is_empty()
    }

    pub fn message_count(&self) -> usize {
        self.messages.len()
    }

    /// The code in the runtime library is written without this option.
    fn uses_forward_declarations(&self) -> bool {
        !self.is_bundled && self.context.options.headers_use_forward_declarations
    }

    pub fn header(&self) -> String {
        let mut imports = ImportWriter::new(self.context.options, self.is_bundled);
        if self.is_bundled {
            imports.add_runtime_import("GPBDescriptor.h");
            imports.add_runtime_import("GPBMessage.h");
            imports.add_runtime_import("GPBRootObject.h");
        } else {
            imports.add_runtime_import("GPBProtocolBuffers.h");
        }
        let mut files = HashSet::new();
        if self.uses_forward_declarations() {
            files.extend(self.public_imports());
        } else if self.context.options.generate_minimal_imports {
            files.extend(self.public_imports());
            self.add_needed_files(&mut files);
        } else {
            files.extend(&self.file.dependencies);
        }
        self.add_imports(&mut imports, files, &[]);
        self.write_file(&imports, &SourceParts::default(), |p| {
            self.write_header_body(p);
        })
    }

    /// The source with the code of all types.
    pub fn source(&self) -> String {
        let mut declarations = BTreeSet::new();
        for message in &self.messages {
            message.add_class_references(&mut declarations);
        }
        for extension in &self.extensions {
            extension.add_class_references(&mut declarations);
        }
        let mut parts = SourceParts {
            extension_files: &self.extension_files,
            ..Default::default()
        };
        if self.messages.iter().any(MessageGenerator::has_oneofs) {
            parts.ignored_warnings.push("direct-ivar-access");
        }
        if !declarations.is_empty() {
            parts
                .ignored_warnings
                .push("dollar-in-identifier-extension");
        }
        if self.has_enums() {
            parts.system_headers.push("stdatomic.h");
        }
        self.write_source(&parts, |p| {
            write_class_declarations(p, &declarations);
            self.write_root(p);
            self.write_file_description(p);
            if has_well_known_type_methods(&self.file.name) {
                write_category_link(p, &self.file.name);
            }
            for generator in &self.enums {
                generator.write_source(p);
            }
            for message in &self.messages {
                message.write_source(p, &self.names.description);
            }
        })
    }

    /// The source with what does not belong to a type, if every type has its
    /// own source.
    pub fn global_source(&self) -> String {
        let mut declarations = BTreeSet::new();
        for extension in &self.extensions {
            extension.add_class_references(&mut declarations);
        }
        let mut parts = SourceParts {
            extension_files: &self.extension_files,
            ..Default::default()
        };
        if !declarations.is_empty() {
            parts
                .ignored_warnings
                .push("dollar-in-identifier-extension");
        }
        self.write_source(&parts, |p| {
            write_class_declarations(p, &declarations);
            self.write_root(p);
        })
    }

    /// The source with all enums, if every message has its own source.
    pub fn enum_source(&self) -> String {
        let parts = SourceParts {
            system_headers: vec!["stdatomic.h"],
            ..Default::default()
        };
        self.write_source(&parts, |p| {
            for generator in &self.enums {
                generator.write_source(p);
            }
        })
    }

    /// The source for one message.
    pub fn message_source(&self, index: usize) -> String {
        let message = &self.messages[index];
        let mut declarations = BTreeSet::new();
        message.add_class_references(&mut declarations);
        let mut parts = SourceParts::default();
        if message.has_oneofs() {
            parts.ignored_warnings.push("direct-ivar-access");
        }
        self.write_source(&parts, |p| {
            write_class_declarations(p, &declarations);
            self.write_file_description(p);
            message.write_source(p, &self.names.description);
        })
    }

    fn public_imports(&self) -> impl Iterator<Item = FileId> + '_ {
        let indexes = self.file.public_dependencies.iter();
        indexes.map(|index| self.file.dependencies[*index as usize])
    }

    /// Adds the files that have the types of fields and extensions.
    fn add_needed_files(&self, files: &mut HashSet<FileId>) {
        for message in &self.messages {
            message.add_needed_files(files);
        }
        for extension in &self.extensions {
            extension.add_needed_files(files);
        }
    }

    fn write_source(&self, parts: &SourceParts, body: impl FnOnce(&mut Printer)) -> String {
        let options = self.context.options;
        let mut imports = ImportWriter::new(options, self.is_bundled);
        imports.add_runtime_import("GPBProtocolBuffers_RuntimeSupport.h");
        if has_well_known_type_methods(&self.file.name) {
            imports.add_runtime_import("GPBWellKnownTypes.h");
        }
        imports.add_file(self.file);
        let mut files = HashSet::new();
        // Otherwise the header has all the imports.
        if self.uses_forward_declarations() {
            if options.generate_minimal_imports {
                self.add_needed_files(&mut files);
            } else {
                let public: HashSet<FileId> = self.public_imports().collect();
                let imported = self.file.dependencies.iter().copied();
                files.extend(imported.filter(|file| !public.contains(file)));
            }
        }
        self.add_imports(&mut imports, files, parts.extension_files);
        self.write_file(&imports, parts, body)
    }

    /// Adds files in the order of the imports. Those that are not imported
    /// directly come last.
    fn add_imports(
        &self,
        imports: &mut ImportWriter,
        mut files: HashSet<FileId>,
        extension_files: &[FileId],
    ) {
        let pool = self.context.pool;
        let dependencies = &self.file.dependencies;
        let is_direct = |file: &FileId| dependencies.contains(file);
        let (direct, indirect): (Vec<FileId>, Vec<FileId>) =
            extension_files.iter().partition(|file| is_direct(file));
        files.extend(direct);
        for file in dependencies {
            if files.remove(file) {
                imports.add_file(&pool[*file]);
            }
        }
        let mut rest: Vec<FileId> = files.into_iter().collect();
        rest.sort_by_key(|file| &pool[*file].name);
        for file in indirect.into_iter().chain(rest) {
            imports.add_file(&pool[file]);
        }
    }

    fn write_file(
        &self,
        imports: &ImportWriter,
        parts: &SourceParts,
        body: impl FnOnce(&mut Printer),
    ) -> String {
        let mut p = Printer::new();
        p.push_variables(vec![
            sub("root_class_name", &self.names.root_class),
            sub("file_unique_symbol_name", &self.names.unique_symbol),
            sub("file_registry_function_name", &self.names.registry_function),
            sub(
                "google_protobuf_runtime_support",
                format!("GOOGLE_PROTOBUF_OBJC_EXPECTED_GENCODE_VERSION_{VERSION}"),
            ),
        ]);
        p.emit(
            vec![
                sub("filename", &self.file.name),
                sub("version", VERSION),
                call("runtime_imports", |p| imports.print_runtime_imports(p)),
                call("system_imports", |p| {
                    for header in &parts.system_headers {
                        p.emit(vec![sub("header", header)], "#import <$header$>\n");
                    }
                    if !parts.system_headers.is_empty() {
                        p.emit(vec![], "\n");
                    }
                }),
                call("file_imports", |p| imports.print_file_imports(p)),
                call("ignored_warnings", |p| {
                    for warning in &parts.ignored_warnings {
                        p.emit(
                            vec![sub("warning", warning)],
                            "#pragma clang diagnostic ignored \"-W$warning$\"\n",
                        );
                    }
                }),
            ],
            r#"
              // Generated by the protocol buffer compiler.  DO NOT EDIT!
              // NO CHECKED-IN PROTOBUF GENCODE
              // clang-format off
              // source: $filename$

              $runtime_imports$

              #if GOOGLE_PROTOBUF_OBJC_VERSION < $version$
              #error This file was generated by a newer version of protoc which is incompatible with your Protocol Buffer library sources.
              #endif
              #if $version$ < GOOGLE_PROTOBUF_OBJC_MIN_SUPPORTED_VERSION
              #error This file was generated by an older version of protoc which is incompatible with your Protocol Buffer library sources.
              #endif

              $system_imports$
              $file_imports$
              // @@protoc_insertion_point(imports)

              #pragma clang diagnostic push
              #pragma clang diagnostic ignored "-Wdeprecated-declarations"
              $ignored_warnings$
            "#,
        );
        p.emit(vec![], "\n");
        body(&mut p);
        p.emit(vec![], "\n");
        p.emit(
            vec![],
            r#"
              #pragma clang diagnostic pop

              // @@protoc_insertion_point(global_scope)

              // clang-format on
            "#,
        );
        p.into_string()
    }

    fn write_header_body(&self, p: &mut Printer) {
        let mut declarations = BTreeSet::new();
        for message in &self.messages {
            message.add_forward_declarations(self.uses_forward_declarations(), &mut declarations);
        }
        p.emit(vec![], "CF_EXTERN_C_BEGIN\n\n");
        if !declarations.is_empty() {
            for declaration in &declarations {
                p.emit(vec![sub("declaration", declaration)], "$declaration$\n");
            }
            p.emit(vec![], "\n");
        }
        p.emit(vec![], "NS_ASSUME_NONNULL_BEGIN\n\n");
        for generator in &self.enums {
            generator.write_header(p);
        }
        let outer_extensions = &self.extensions[..self.outer_extension_count];
        if self.context.options.has_function_extensions() {
            p.emit(
                vec![],
                r#"
                  #pragma mark - $file_unique_symbol_name$ extension registry

                  /**
                   * An @c GPBExtensionRegistry that includes all the extensions defined by
                   * this file and all files that it depends on.
                   **/
                  GPBExtensionRegistry *$file_registry_function_name$(void);
                "#,
            );
            p.emit(vec![], "\n");
            for extension in outer_extensions {
                extension.write_function_declaration(p);
            }
        }
        if self.context.options.has_class_based_extensions() {
            write_root_interface(p);
            if !outer_extensions.is_empty() {
                p.emit(vec![], "@interface $root_class_name$ (DynamicMethods)\n");
                for extension in outer_extensions {
                    extension.write_method_declaration(p);
                }
                p.emit(vec![], "@end\n\n");
            }
        }
        for message in &self.messages {
            message.write_header(p);
        }
        p.emit(
            vec![],
            r#"
              NS_ASSUME_NONNULL_END

              CF_EXTERN_C_END
            "#,
        );
    }

    /// Writes the code that registers extensions.
    fn write_root(&self, p: &mut Printer) {
        let options = self.context.options;
        if options.has_function_extensions() {
            p.emit(
                vec![],
                "#pragma mark - $file_unique_symbol_name$ extension registry\n\n",
            );
            self.write_registry_function(p);
            p.emit(vec![], "\n");
        }
        if options.has_class_based_extensions() {
            p.emit(
                vec![],
                r#"
                  #pragma mark - $root_class_name$

                  @implementation $root_class_name$
                "#,
            );
            p.emit(vec![], "\n");
            if self.extensions.is_empty() && self.extension_files.is_empty() {
                p.emit(
                    vec![],
                    r#"
                      // No extensions in the file and no imports or none of the imports (direct or
                      // indirect) defined extensions, so no need to generate +extensionRegistry.
                    "#,
                );
            } else if options.extension_mode == ExtensionMode::Migration {
                p.emit(
                    vec![],
                    r#"
                      + (GPBExtensionRegistry*)extensionRegistry {
                        return $file_unique_symbol_name$_Registry();
                      }
                    "#,
                );
            } else {
                self.write_registry_method(p);
            }
            p.emit(vec![], "\n");
            p.emit(vec![], "@end\n");
        }
        p.emit(vec![], "\n");
    }

    fn write_registry_method(&self, p: &mut Printer) {
        p.emit(
            vec![
                call("register_local_extensions", |p| {
                    if !self.extensions.is_empty() {
                        self.write_registration(p);
                    }
                }),
                call("register_imports", |p| {
                    self.write_import_registration(p, |file| {
                        format!(
                            "[{} extensionRegistry]",
                            self.context.names.root_class(file)
                        )
                    });
                }),
            ],
            r#"
              + (GPBExtensionRegistry*)extensionRegistry {
                // This is called by +initialize so there is no need to worry
                // about thread safety and initialization of registry.
                static GPBExtensionRegistry* registry = nil;
                if (!registry) {
                  registry = [[GPBExtensionRegistry alloc] init];
                  $register_local_extensions$;
                  $register_imports$
                }
                return registry;
              }
            "#,
        );
    }

    fn write_registration(&self, p: &mut Printer) {
        p.emit(
            vec![call("descriptions", |p| {
                for extension in &self.extensions {
                    extension.write_description(p);
                }
            })],
            r#"
              static GPBExtensionDescription descriptions[] = {
                $descriptions$
              };
              for (size_t i = 0; i < sizeof(descriptions) / sizeof(descriptions[0]); ++i) {
                GPBExtensionDescriptor *extension =
                    [[GPBExtensionDescriptor alloc] initWithExtensionDescription:&descriptions[i]
                                                                  runtimeSupport:&$google_protobuf_runtime_support$];
                [registry addExtension:extension];
                [self globallyRegisterExtension:extension];
                [extension release];
              }
            "#,
        );
    }

    /// Writes the calls that add the extensions of imported files. The
    /// function returns the expression for the registry of a file.
    fn write_import_registration(&self, p: &mut Printer, registry: impl Fn(FileId) -> String) {
        if self.extension_files.is_empty() {
            p.emit(
                vec![],
                r#"
                  // None of the imports (direct or indirect) defined extensions, so no need to add
                  // them to this registry.
                "#,
            );
            return;
        }
        p.emit(
            vec![],
            "// Merge in the imports (direct or indirect) that defined extensions.\n",
        );
        for file in &self.extension_files {
            p.emit(
                vec![sub("registry", registry(*file))],
                "[registry addExtensions:$registry$];\n",
            );
        }
    }

    fn write_registry_function(&self, p: &mut Printer) {
        let is_migration = self.context.options.extension_mode == ExtensionMode::Migration;
        p.emit(
            vec![
                call("register_local_extensions", |p| {
                    for extension in &self.extensions {
                        extension.write_registry_call(p);
                    }
                    for extension in self.extensions.iter().filter(|_| is_migration) {
                        extension.write_global_registry_call(p);
                    }
                }),
                call("register_imports", |p| {
                    self.write_import_registration(p, |file| {
                        format!("{}()", self.context.names.unique_symbol(file, "Registry"))
                    });
                }),
                call("extension_functions", |p| {
                    for extension in &self.extensions {
                        extension.write_function(p);
                    }
                }),
            ],
            r#"
              GPBExtensionRegistry *$file_unique_symbol_name$_Registry(void) {
                static GPBExtensionRegistry *registry = nil;
                static dispatch_once_t onceToken;
                dispatch_once(&onceToken, ^{
                  registry = [[GPBExtensionRegistry alloc] init];
                  $register_local_extensions$;
                  $register_imports$
                });
                return registry;
              }

              $extension_functions$
            "#,
        );
    }

    /// Writes the package and prefix, which the descriptors of messages refer
    /// to.
    fn write_file_description(&self, p: &mut Printer) {
        if self.messages.is_empty() {
            return;
        }
        let prefix = self.context.names.file_prefix(self.id);
        let quoted = |is_known: bool, text: &str| match is_known {
            true => format!("\"{text}\""),
            false => "NULL".to_string(),
        };
        let has_prefix = !prefix.is_empty() || prefix_option(self.file).is_some();
        let package = &self.file.package;
        p.emit(
            vec![
                sub("name", &self.names.description),
                sub("package", quoted(!package.is_empty(), package)),
                sub("prefix", quoted(has_prefix, &prefix)),
            ],
            r#"
              static GPBFilePackageAndPrefix $name$ = {
                .package = $package$,
                .prefix = $prefix$
              };
            "#,
        );
        p.emit(vec![], "\n");
    }
}

fn write_root_interface(p: &mut Printer) {
    p.emit(
        vec![],
        r#"
          #pragma mark - $root_class_name$

          /**
           * Exposes the extension registry for this file.
           *
           * The base class provides:
           * @code
           *   + (GPBExtensionRegistry *)extensionRegistry;
           * @endcode
           * which is a @c GPBExtensionRegistry that includes all the extensions defined by
           * this file and all files that it depends on.
           **/
          GPB_FINAL @interface $root_class_name$ : GPBRootObject
          @end
        "#,
    );
    p.emit(vec![], "\n");
}

fn write_class_declarations(p: &mut Printer, declarations: &BTreeSet<String>) {
    if declarations.is_empty() {
        return;
    }
    p.emit(
        vec![call("declarations", |p| {
            for declaration in declarations {
                p.emit(vec![sub("declaration", declaration)], "$declaration$\n");
            }
        })],
        r#"
          #pragma mark - Objective-C Class declarations
          // Forward declarations of Objective-C classes that we can use as
          // static values in struct initializers.
          // We don't use [Foo class] because it is not a static value.
          $declarations$
        "#,
    );
    p.emit(vec![], "\n");
}

/// Writes a function that makes the linker keep the methods that the runtime
/// library adds to the types of the file.
fn write_category_link(p: &mut Printer, file: &str) {
    let base_name = file.rsplit('/').next().unwrap_or(file);
    p.emit(
        vec![sub("name", strip_proto(base_name))],
        r#"
          // This is to help make sure that the GPBWellKnownTypes.* categories get linked and
          // developers do not have to use the `-ObjC` linker flag. More information
          // here: https://medium.com/ios-os-x-development/categories-in-static-libraries-78e41f8ddb96
          __attribute__((used)) static NSString* $name$_importCategories(void) {
            return GPBWellKnownTypesErrorDomain;
          }
        "#,
    );
    p.emit(vec![], "\n");
}
