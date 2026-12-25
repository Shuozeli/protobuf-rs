//! Checks of the command line tool that are not part of compiling a file.

use protoc_rs_analyzer::dynamic::{DynamicMessage, Value};
use protoc_rs_analyzer::pool::*;
use protoc_rs_analyzer::{features, Severity};
use protoc_rs_schema::plugin::{FEATURE_PROTO3_OPTIONAL, FEATURE_SUPPORTS_EDITIONS};
use protoc_rs_schema::{Edition, FieldType, OptionTargetType};
use std::collections::{HashMap, HashSet};

use crate::error_printer::ErrorPrinter;

/// What a code generator can handle.
pub(crate) struct GeneratorSupport<'a> {
    pub(crate) name: &'a str,
    pub(crate) features: u64,
    pub(crate) minimum_edition: Edition,
    pub(crate) maximum_edition: Edition,
}

/// Checks compiled files. All problems are printed; the result is false if
/// there was one.
pub(crate) fn check_files(pool: &DescriptorPool, files: &[FileId], printer: &ErrorPrinter) -> bool {
    let mut is_ok = true;
    for file in files {
        is_ok &= check_option_imports(pool, *file, printer);
        warn_about_generic_services(pool, *file, printer);
        is_ok &= check_reserved_numbers(pool, *file, printer);
    }
    for file in files {
        is_ok &= check_option_targets(pool, *file, printer);
    }
    is_ok
}

/// Options of files imported with `import option` may be missing at run time,
/// so they must not decide what is redacted.
fn check_option_imports(pool: &DescriptorPool, file: FileId, printer: &ErrorPrinter) -> bool {
    let names = pool[file].option_dependencies.iter();
    for import in names.filter_map(|name| pool.find_file(name)) {
        let mut visited = HashMap::new();
        let elements = pool.elements(import).into_iter();
        let mut markers = elements.filter(|element| match element {
            Element::Field(id) => pool[*id].is_extension && is_redacted(pool, *id, &mut visited),
            _ => false,
        });
        let Some(Element::Field(marker)) = markers.by_ref().last() else {
            continue;
        };
        let message = format!(
            "Option dependency {} contains a custom option {} marked debug_redact, which is used \
             to mark fields that need to be redacted in debug string APIs. Switch to a regular \
             import or remove the debug_redact annotation to avoid potentially leaking sensitive \
             data.",
            pool[import].name, pool[marker].full_name
        );
        printer.print_about_file(&pool[file].name, Severity::Error, &message);
        return false;
    }
    true
}

fn is_redacted(pool: &DescriptorPool, id: FieldId, visited: &mut HashMap<MessageId, bool>) -> bool {
    let field = &pool[id];
    let is_redacting_value = |id: &EnumValueId| {
        let options = pool[*id].settings.options.as_ref();
        options.is_some_and(|options| options.debug_redact == Some(true))
    };
    if field
        .enum_type
        .is_some_and(|id| pool[id].values.iter().any(is_redacting_value))
    {
        return true;
    }
    let Some(message) = field.message_type else {
        return false;
    };
    if let Some(known) = visited.get(&message) {
        return *known;
    }
    visited.insert(message, false);
    let mut fields = pool[message].fields.iter();
    let has_redacted = fields.any(|field| is_redacted(pool, *field, visited));
    visited.insert(message, has_redacted);
    has_redacted
}

fn warn_about_generic_services(pool: &DescriptorPool, file: FileId, printer: &ErrorPrinter) {
    let options = pool[file].settings.options.as_ref();
    let is_generic = options.is_some_and(|options| {
        options.cc_generic_services == Some(true)
            || options.java_generic_services == Some(true)
            || options.py_generic_services == Some(true)
    });
    if is_generic {
        printer.print_about_file(
            &pool[file].name,
            Severity::Warning,
            "Generic services (cc_generic_services, java_generic_services, and \
             py_generic_services) are deprecated in favor of using plugins that generate code \
             specific to your particular RPC system. Additional code generator options may be \
             required to enable generic services and total removal of these options is planned in \
             future breaking releases.",
        );
    }
}

fn check_reserved_numbers(pool: &DescriptorPool, file: FileId, printer: &ErrorPrinter) -> bool {
    let fields = pool.fields_with_reserved_numbers(file);
    for _ in &fields {
        let message = reserved_number_message();
        printer.print_about_file(&pool[file].name, Severity::Error, &message);
    }
    fields.is_empty()
}

fn check_option_targets(pool: &DescriptorPool, file: FileId, printer: &ErrorPrinter) -> bool {
    let mut is_ok = true;
    let file_name = &pool[file].name;
    for element in pool.elements(file) {
        let Some((type_name, bytes)) = pool.options_bytes(element) else {
            continue;
        };
        let (pool, message_type) = match pool.find_message(type_name) {
            Some(id) => (pool, Some(id)),
            None => {
                let pool = protoc_rs_analyzer::builtin_pool();
                (pool, pool.find_message(type_name))
            }
        };
        let options = message_type.and_then(|id| DynamicMessage::from_bytes(pool, id, &bytes).ok());
        let mut misplaced = Vec::new();
        if let Some(options) = options {
            find_misplaced_options(pool, &options, target_type(element), &mut misplaced);
        }
        for option in misplaced {
            let message = format!(
                "Option {} cannot be set on an entity of type `{}`.",
                pool[option].full_name,
                target_name(element)
            );
            printer.print_about_file(file_name, Severity::Error, &message);
            is_ok = false;
        }
    }
    is_ok
}

fn target_type(element: Element) -> OptionTargetType {
    match element {
        Element::File(_) => OptionTargetType::File,
        Element::ExtensionRange(..) => OptionTargetType::ExtensionRange,
        Element::Message(_) => OptionTargetType::Message,
        Element::Field(_) => OptionTargetType::Field,
        Element::Oneof(_) => OptionTargetType::Oneof,
        Element::Enum(_) => OptionTargetType::Enum,
        Element::EnumValue(_) => OptionTargetType::EnumEntry,
        Element::Service(_) => OptionTargetType::Service,
        Element::Method(_) => OptionTargetType::Method,
    }
}

fn target_name(element: Element) -> &'static str {
    match element {
        Element::File(_) => "file",
        Element::ExtensionRange(..) => "extension range",
        Element::Message(_) => "message",
        Element::Field(_) => "field",
        Element::Oneof(_) => "oneof",
        Element::Enum(_) => "enum",
        Element::EnumValue(_) => "enum entry",
        Element::Service(_) => "service",
        Element::Method(_) => "method",
    }
}

/// Finds the options that name other kinds of elements as their targets.
fn find_misplaced_options(
    pool: &DescriptorPool,
    message: &DynamicMessage,
    target: OptionTargetType,
    misplaced: &mut Vec<FieldId>,
) {
    for field in message.present_fields(pool) {
        let node = &pool[field.field];
        let options = node.settings.options.as_ref();
        let targets = options.map_or(&[][..], |options| &options.targets);
        if !targets.is_empty() && !targets.contains(&target) {
            misplaced.push(field.field);
        }
        if node.kind() != FieldType::Message {
            continue;
        }
        for value in &field.values {
            if let Value::Message(nested) = value {
                find_misplaced_options(pool, nested, target, misplaced);
            }
        }
    }
}

pub(crate) fn warn_about_public_imports(
    pool: &DescriptorPool,
    files: &[FileId],
    allowed: &HashSet<String>,
) {
    for file in files {
        let file = &pool[*file];
        for index in &file.public_dependencies {
            let import = &pool[file.dependencies[*index as usize]].name;
            if !allowed.contains(import) {
                eprintln!(
                    "warning: The BUILD file does not export the proto_library() associated with \
                     the public import of \"{import}\". Please remove the public import from the \
                     .proto file or add the associated proto_library() to the exports declaration \
                     in the BUILD file."
                );
            }
        }
    }
}

fn skips_edition_check(file: &str) -> bool {
    let prefixes = [
        "google/protobuf/",
        "upb/",
        "com/google/protobuf/",
        "conformance/test_protos/",
        "test_messages_edition_unstable",
    ];
    prefixes.iter().any(|prefix| file.starts_with(prefix))
}

pub(crate) fn check_editions(pool: &DescriptorPool, files: &[FileId]) -> bool {
    let maximum = features::MAXIMUM_EDITION;
    let mut files = files.iter().map(|file| &pool[*file]);
    let newer = files.find(|file| file.edition > maximum && !skips_edition_check(&file.name));
    if let Some(file) = newer {
        eprintln!(
            "{}: is a file using edition {}, which is later than the protoc maximum supported \
             edition {maximum}.",
            file.name, file.edition
        );
    }
    newer.is_none()
}

fn has_proto3_optional(pool: &DescriptorPool, id: MessageId) -> bool {
    let message = &pool[id];
    message.oneofs.iter().any(|oneof| pool.is_synthetic(*oneof))
        || message
            .nested
            .iter()
            .any(|nested| has_proto3_optional(pool, *nested))
}

impl GeneratorSupport<'_> {
    pub(crate) fn check_proto3_optional(&self, pool: &DescriptorPool, files: &[FileId]) -> bool {
        if self.features & FEATURE_PROTO3_OPTIONAL != 0 {
            return true;
        }
        let mut files = files.iter().map(|file| &pool[*file]);
        let unsupported = files.find(|file| {
            file.edition == Edition::PROTO3
                && file
                    .messages
                    .iter()
                    .any(|message| has_proto3_optional(pool, *message))
        });
        if let Some(file) = unsupported {
            eprintln!(
                "{}: is a proto3 file that contains optional fields, but code generator {} hasn't \
                 been updated to support optional fields in proto3. Please ask the owner of this \
                 code generator to support proto3 optional.",
                file.name, self.name
            );
        }
        unsupported.is_none()
    }

    pub(crate) fn check_editions(&self, pool: &DescriptorPool, files: &[FileId]) -> bool {
        for file in files.iter().map(|file| &pool[*file]) {
            let (name, edition, generator) = (&file.name, file.edition, self.name);
            if edition < Edition::V2023 || skips_edition_check(name) {
                continue;
            }
            if self.features & FEATURE_SUPPORTS_EDITIONS == 0 {
                // Without a line break at the end, like the official program.
                eprint!(
                    "{name}: is an editions file, but code generator {generator} hasn't been \
                     updated to support editions yet.  Please ask the owner of this code \
                     generator to add support or switch back to proto2/proto3.\n\nSee \
                     https://protobuf.dev/editions/overview/ for more information."
                );
                return false;
            }
            if edition < self.minimum_edition {
                eprintln!(
                    "{name}: is a file using edition {edition}, which isn't supported by code \
                     generator {generator}.  Please upgrade your file to at least edition {}.",
                    self.minimum_edition
                );
                return false;
            }
            if edition > self.maximum_edition {
                eprintln!(
                    "{name}: is a file using edition {edition}, which isn't supported by code \
                     generator {generator}.  Please ask the owner of this code generator to add \
                     support or switch back to a maximum of edition {}.",
                    self.maximum_edition
                );
                return false;
            }
        }
        true
    }
}
