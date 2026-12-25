//! Extensions of messages.

use crate::analyzer::pool::{DescriptorPool, Field, FieldId, FileId, MessageId};
use crate::generator::{call, sub, Printer};
use crate::languages::objc::comments::CommentStyle;
use crate::languages::objc::context::{class_reference, class_reference_declaration, Context};
use crate::languages::objc::field_types::{
    data_type, default_value, flags_expression, generic_value_member,
};
use crate::languages::objc::names::is_retained_name;
use std::collections::{BTreeSet, HashSet};

/// Whether an extension defines an option for `.proto` files.
pub fn is_custom_option(pool: &DescriptorPool, extension: FieldId) -> bool {
    let extended = pool[extension].containing_type;
    extended.is_some_and(|id| pool[pool[id].file].name == "google/protobuf/descriptor.proto")
}

pub struct ExtensionGenerator<'a> {
    context: &'a Context<'a>,
    extension: &'a Field,
    /// The class that has the method.
    class: String,
    method: String,
    function: String,
}

impl<'a> ExtensionGenerator<'a> {
    pub fn new(context: &'a Context<'a>, id: FieldId) -> Self {
        Self {
            context,
            extension: &context.pool[id],
            class: context.names.extension_class(id),
            method: context.names.extension_method(id),
            function: context.names.extension_function(id),
        }
    }

    fn class_of(&self, message: Option<MessageId>) -> Option<String> {
        message.map(|id| self.context.names.class(id))
    }

    fn extended_class(&self) -> String {
        let class = self.class_of(self.extension.containing_type);
        class.unwrap_or_default()
    }

    /// Writes the declaration of a method or function with that name.
    fn write_declaration(&self, p: &mut Printer, name: &str, template: &str) {
        let extension = self.extension;
        self.context
            .comments
            .write(p, &extension.path, CommentStyle::Normal);
        let storage_attribute = match is_retained_name(name) {
            true => "NS_RETURNS_NOT_RETAINED",
            false => "",
        };
        let options = extension.settings.options.as_ref();
        let deprecated_attribute = self.context.inherited_deprecated_attribute(
            options.and_then(|options| options.deprecated),
            &extension.full_name,
            extension.file,
        );
        p.emit(
            vec![
                sub("name", name),
                sub("storage_attribute", storage_attribute),
                sub("deprecated_attribute", deprecated_attribute),
            ],
            template,
        );
    }

    pub fn write_function_declaration(&self, p: &mut Printer) {
        self.write_declaration(
            p,
            &self.function,
            "GPBExtensionDescriptor *$name$(void)$ storage_attribute$$ deprecated_attribute$;\n",
        );
    }

    pub fn write_method_declaration(&self, p: &mut Printer) {
        self.write_declaration(
            p,
            &self.method,
            "+ (GPBExtensionDescriptor *)$name$$ storage_attribute$$ deprecated_attribute$;\n",
        );
    }

    pub fn write_registry_call(&self, p: &mut Printer) {
        p.emit(
            vec![sub("function", &self.function)],
            "[registry addExtension:$function$()];\n",
        );
    }

    pub fn write_global_registry_call(&self, p: &mut Printer) {
        p.emit(
            vec![sub("function", &self.function)],
            "[GPBRootObject globallyRegisterExtension:$function$()];\n",
        );
    }

    /// Writes the members of a `GPBExtensionDescription`.
    fn write_description_members(&self, p: &mut Printer) {
        let extension = self.extension;
        let names = self.context.names;
        let mut flags = Vec::new();
        if extension.is_repeated() {
            flags.push("GPBExtensionRepeated");
        }
        if extension.is_packed() {
            flags.push("GPBExtensionPacked");
        }
        let flags = flags_expression("GPBExtensionOptions", "GPBExtensionNone", &flags);
        let enum_function = extension
            .enum_type
            .map(|id| names.enumeration(id) + "_EnumDescriptor");
        let message_class = self.class_of(extension.message_type);
        let message_class = message_class.map(|class| class_reference(&class));
        p.emit(
            vec![
                sub("default_name", generic_value_member(extension)),
                sub("default", default_value(names, extension)),
                sub("class", &self.class),
                sub("method", &self.method),
                sub("extended_class", class_reference(&self.extended_class())),
                sub(
                    "message_class",
                    message_class.unwrap_or_else(|| "Nil".to_string()),
                ),
                sub(
                    "enum_function",
                    enum_function.unwrap_or_else(|| "NULL".to_string()),
                ),
                sub("number", extension.number),
                sub("data_type", data_type(extension.kind())),
                sub("flags", flags),
            ],
            r#"
              .defaultValue.$default_name$ = $default$,
              .singletonName = GPBStringifySymbol($class$) "_$method$",
              .extendedClass.clazz = $extended_class$,
              .messageOrGroupClass.clazz = $message_class$,
              .enumDescriptorFunc = $enum_function$,
              .fieldNumber = $number$,
              .dataType = GPBDataType$data_type$,
              .options = $flags$,
            "#,
        );
    }

    /// Writes an item of a list of descriptions.
    pub fn write_description(&self, p: &mut Printer) {
        p.emit(
            vec![call("members", |p| self.write_description_members(p))],
            r#"
              {
                $members$
              },
            "#,
        );
    }

    /// Writes the function that returns the descriptor.
    pub fn write_function(&self, p: &mut Printer) {
        p.emit(
            vec![
                sub("function", &self.function),
                call("members", |p| self.write_description_members(p)),
            ],
            r#"
              GPBExtensionDescriptor *$function$(void) {
                static GPBExtensionDescription description = {
                  $members$
                };
                static GPBExtensionDescriptor *extension;
                static dispatch_once_t onceToken;
                dispatch_once(&onceToken, ^{
                  extension =
                    [[GPBExtensionDescriptor alloc] initWithExtensionDescription:&description
                                                                  runtimeSupport:&$google_protobuf_runtime_support$];
                });
                return extension;
              }
            "#,
        );
    }

    /// Adds the classes that the description refers to.
    pub fn add_class_references(&self, declarations: &mut BTreeSet<String>) {
        let classes = [
            Some(self.extended_class()),
            self.class_of(self.extension.message_type),
        ];
        let classes = classes.into_iter().flatten();
        declarations.extend(classes.map(|class| class_reference_declaration(&class)));
    }

    /// Adds the other files that have the types of the extension.
    pub fn add_needed_files(&self, files: &mut HashSet<FileId>) {
        let pool = self.context.pool;
        let extension = self.extension;
        let messages = [extension.containing_type, extension.message_type];
        let needed = messages.into_iter().flatten().map(|id| pool[id].file);
        let needed = needed.chain(extension.enum_type.map(|id| pool[id].file));
        files.extend(needed.filter(|file| *file != extension.file));
    }
}
