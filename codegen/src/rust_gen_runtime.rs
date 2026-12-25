//! Runtime-backed Rust code generator.
//!
//! Generates Rust structs and enums from a `FileDescriptorSet` that are backed
//! by `protoc-rs-runtime` types: `Message` trait, `CachedSize`, `UnknownFields`,
//! `EnumValue<E>`, and `MessageField<T>`.
//!
//! The code only says which field is encoded how. The work is done in
//! `protoc_rs_runtime::field` and `protoc_rs_runtime::codec`.

use std::collections::{BTreeMap, HashMap};

use protoc_rs_analyzer::pool::{DescriptorPool, Element, EnumId, FieldId, FileId, MessageId};
use protoc_rs_analyzer::problem::{FileDatabase, Problem};
use protoc_rs_analyzer::{BuildConfig, PoolBuilder, Severity};
use protoc_rs_schema::{FileDescriptorProto, FileDescriptorSet};

use crate::code_writer::CodeWriter;
use crate::runtime_model::{
    to_upper_camel, EnumVariant, Field, Message, Model, Oneof, OneofField, Scope, Shape,
};
use crate::rust_gen::CodeGenError;
use crate::service_gen_runtime;

/// Options for runtime code generation.
#[derive(Debug, Clone, Default)]
pub struct RuntimeCodeGenOptions {
    /// Generate code for the JSON format of Protobuf, also for `serde`.
    pub json: bool,
    /// Cargo feature that turns the code for JSON on. Without it, the code is
    /// always there.
    pub json_feature: Option<String>,
}

/// Generate runtime-backed Rust code for all files in a `FileDescriptorSet`.
///
/// Returns a map from file name (e.g. `"my.package.rs"`) to generated Rust source code.
pub fn generate_rust_runtime(
    fds: &FileDescriptorSet,
) -> Result<HashMap<String, String>, CodeGenError> {
    generate_rust_runtime_with_options(fds, &RuntimeCodeGenOptions::default())
}

/// Generate runtime-backed Rust code with custom options.
///
/// Files with the same package end up in the same source file.
pub fn generate_rust_runtime_with_options(
    fds: &FileDescriptorSet,
    options: &RuntimeCodeGenOptions,
) -> Result<HashMap<String, String>, CodeGenError> {
    let mut database = Files {
        files: &fds.file,
        errors: Vec::new(),
    };
    let mut builder = PoolBuilder::new(&mut database, BuildConfig::for_generators());
    let mut packages: BTreeMap<String, Vec<FileId>> = BTreeMap::new();
    for file in &fds.file {
        let name = file.name.as_deref().unwrap_or_default();
        let Some(id) = builder.find_file(name) else {
            return Err(CodeGenError::InvalidFiles(database.errors.join("\n")));
        };
        let module = match file.package.as_deref() {
            None | Some("") => name.trim_end_matches(".proto").replace('/', "."),
            Some(package) => package.to_string(),
        };
        packages.entry(module).or_default().push(id);
    }
    let pool = builder.into_pool();
    let all_files: Vec<FileId> = packages.values().flatten().copied().collect();
    let messages = all_files.iter().flat_map(|file| messages_of(&pool, *file));
    let messages: Vec<MessageId> = messages.collect();
    let generator = Generator {
        model: Model::new(&pool, &all_files, &messages),
        options,
    };
    let sources = packages.into_iter().filter_map(|(module, files)| {
        let source = generator.package(&files)?;
        Some((format!("{module}.rs"), source))
    });
    Ok(sources.collect())
}

struct Files<'a> {
    files: &'a [FileDescriptorProto],
    errors: Vec<String>,
}

impl FileDatabase for Files<'_> {
    fn find_file(&mut self, name: &str, _report_missing: bool) -> Option<FileDescriptorProto> {
        let mut files = self.files.iter();
        let file = files.find(|file| file.name.as_deref() == Some(name));
        file.cloned()
    }

    fn report(&mut self, problem: Problem) {
        if problem.severity == Severity::Error {
            let message = format!("{}: {}", problem.file, problem.message);
            self.errors.push(message);
        }
    }
}

fn messages_of(pool: &DescriptorPool, file: FileId) -> Vec<MessageId> {
    let elements = pool.elements(file).into_iter();
    let messages = elements.filter_map(|element| match element {
        Element::Message(id) if !pool.is_map_entry(id) => Some(id),
        _ => None,
    });
    messages.collect()
}

struct Generator<'a> {
    model: Model<'a>,
    options: &'a RuntimeCodeGenOptions,
}

impl Generator<'_> {
    /// `None` if there is nothing to generate.
    fn package(&self, files: &[FileId]) -> Option<String> {
        let pool = self.model.pool;
        let mut w = CodeWriter::new();
        let mut services = String::new();
        for file in files {
            let node = &pool[*file];
            for message in &node.messages {
                self.message(&mut w, *message);
                w.blank();
            }
            for id in &node.enums {
                self.enumeration(&mut w, *id);
                w.blank();
            }
            for extension in &node.extensions {
                self.extension(&mut w, *extension);
                w.blank();
            }
            services.push_str(&service_gen_runtime::generate_runtime_services(
                &pool.file_proto(*file),
                &|name| self.model.path_of_name(name, *file),
            ));
        }
        self.register_types(&mut w, files);
        let code = w.finish();
        if code.is_empty() && services.is_empty() {
            return None;
        }
        let mut source = concat!(
            "// This file is @generated by protoc-rs (runtime backend).\n",
            "#![allow(unused_imports, unused_variables, unreachable_patterns, clippy::all)]\n\n",
        )
        .to_string();
        source.push_str(&code);
        if !services.is_empty() {
            source.push_str(service_gen_runtime::service_error_type());
            source.push('\n');
            source.push_str(&services);
        }
        Some(source)
    }

    // Messages

    fn message(&self, w: &mut CodeWriter, id: MessageId) {
        let node = &self.model.pool[id];
        let message = self.model.message(id);
        w.line("#[derive(Clone, PartialEq)]");
        w.block(&format!("pub struct {}", message.rust_name), |w| {
            for field in &message.fields {
                w.line(&format!("pub {}: {},", field.rust_name, owned_type(field)));
            }
            for oneof in &message.oneofs {
                w.line(&format!(
                    "pub {}: ::core::option::Option<{}::{}>,",
                    oneof.rust_name, message.module, oneof.type_name
                ));
            }
            w.line("pub _cached_size: protoc_rs_runtime::CachedSize,");
            w.line("pub _unknown_fields: protoc_rs_runtime::UnknownFields,");
        });
        debug_impl(w, &message);
        default_impl(w, &message);
        default_accessors(w, &message);
        default_instance_impl(w, &message);
        self.message_impl(w, id, &message);
        if self.options.json {
            self.json_impl(w, &message);
        }
        self.view(w, id, &message);

        let nested = node.nested.iter().copied();
        let nested: Vec<MessageId> = nested
            .filter(|nested| !self.model.pool.is_map_entry(*nested))
            .collect();
        let is_module_empty = nested.is_empty()
            && node.enums.is_empty()
            && node.extensions.is_empty()
            && message.oneofs.is_empty();
        if is_module_empty {
            return;
        }
        w.block(&format!("pub mod {}", message.module), |w| {
            w.line("use super::*;");
            w.blank();
            for id in &node.enums {
                self.enumeration(w, *id);
                w.blank();
            }
            for nested in nested {
                self.message(w, nested);
                w.blank();
            }
            for extension in &node.extensions {
                self.extension(w, *extension);
                w.blank();
            }
            for oneof in &message.oneofs {
                oneof_enums(w, oneof);
            }
        });
    }

    fn message_impl(&self, w: &mut CodeWriter, id: MessageId, message: &Message) {
        let header = format!("impl protoc_rs_runtime::Message for {}", message.rust_name);
        w.block(&header, |w| {
            w.block("fn compute_size(&self) -> u32", |w| {
                w.line("let mut size = 0;");
                for field in &message.fields {
                    let call = field_call(field, Operation::Size);
                    w.line(&format!("size += {call};"));
                }
                for_each_variant(w, message, Side::Owned, |field| {
                    let (codec, number) = (&field.value.codec, field.number);
                    format!("size += protoc_rs_runtime::field::value_size::<{codec}>({number}, v)")
                });
                w.line("size += self._unknown_fields.encoded_len();");
                w.line("self._cached_size.set(size as u32);");
                w.line("size as u32");
            });
            w.block("fn write_to(&self, buf: &mut ::std::vec::Vec<u8>)", |w| {
                for field in &message.fields {
                    w.line(&format!("{};", field_call(field, Operation::Write)));
                }
                for_each_variant(w, message, Side::Owned, |field| {
                    let (codec, number) = (&field.value.codec, field.number);
                    format!("protoc_rs_runtime::field::write_value::<{codec}>({number}, v, buf)")
                });
                w.line("self._unknown_fields.write_to(buf);");
            });
            w.line("fn merge_field(");
            w.indent();
            w.line("&mut self,");
            w.line("field_number: u32,");
            w.line("wire_type: protoc_rs_runtime::WireType,");
            w.line("buf: &[u8],");
            w.line("options: &protoc_rs_runtime::DecodeOptions,");
            w.dedent();
            w.block(
                ") -> ::core::result::Result<usize, protoc_rs_runtime::DecodeError>",
                |w| {
                    w.line("let field = protoc_rs_runtime::field::Field { number: field_number, wire_type, buf, options, unknown: ::core::option::Option::Some(&mut self._unknown_fields) };");
                    merge_arms(w, message, Side::Owned);
                },
            );
            if self.model.has_required_fields(id) {
                required_check(w, message, Side::Owned);
            }
            w.block("fn clear(&mut self)", |w| {
                w.line("*self = ::core::default::Default::default();");
            });
            w.block("fn cached_size(&self) -> &protoc_rs_runtime::CachedSize", |w| {
                w.line("&self._cached_size");
            });
            w.block("fn unknown_fields(&self) -> &protoc_rs_runtime::UnknownFields", |w| {
                w.line("&self._unknown_fields");
            });
            w.block(
                "fn unknown_fields_mut(&mut self) -> &mut protoc_rs_runtime::UnknownFields",
                |w| w.line("&mut self._unknown_fields"),
            );
            w.block("fn full_name() -> &'static str", |w| {
                w.line(&format!("{:?}", message.full_name));
            });
        });
    }

    // Views

    fn view(&self, w: &mut CodeWriter, id: MessageId, message: &Message) {
        let name = &message.view_name;
        w.line("#[derive(Debug, PartialEq)]");
        w.block(&format!("pub struct {name}<'a>"), |w| {
            for field in &message.fields {
                w.line(&format!("pub {}: {},", field.rust_name, view_type(field)));
            }
            for oneof in &message.oneofs {
                w.line(&format!(
                    "pub {}: ::core::option::Option<{}::{}<'a>>,",
                    oneof.rust_name, message.module, oneof.view_name
                ));
            }
            w.line("pub _phantom: ::std::marker::PhantomData<&'a ()>,");
        });
        let header = format!("impl<'a> ::core::default::Default for {name}<'a>");
        w.block(&header, |w| {
            w.block("fn default() -> Self", |w| {
                w.block("Self", |w| {
                    for field in field_names(message) {
                        w.line(&format!("{field}: ::core::default::Default::default(),"));
                    }
                    w.line("_phantom: ::std::marker::PhantomData,");
                });
            });
        });
        let header = format!("impl<'a> protoc_rs_runtime::view::MessageView<'a> for {name}<'a>");
        w.block(&header, |w| {
            w.line("fn merge_field_view(");
            w.indent();
            w.line("&mut self,");
            w.line("field_number: u32,");
            w.line("wire_type: protoc_rs_runtime::WireType,");
            w.line("buf: &'a [u8],");
            w.line("recursion_limit: u32,");
            w.dedent();
            w.block(
                ") -> ::core::result::Result<usize, protoc_rs_runtime::DecodeError>",
                |w| {
                    w.line("let options = protoc_rs_runtime::DecodeOptions { recursion_limit, ..::core::default::Default::default() };");
                    w.line("let field = protoc_rs_runtime::field::Field { number: field_number, wire_type, buf, options: &options, unknown: ::core::option::Option::None };");
                    merge_arms(w, message, Side::View);
                },
            );
            if self.model.has_required_fields(id) {
                required_check(w, message, Side::View);
            }
        });
        into_owned_impl(w, message);
    }

    // JSON

    /// The attribute for items that are only there with a Cargo feature.
    fn json_attribute(&self, w: &mut CodeWriter) {
        if let Some(feature) = &self.options.json_feature {
            w.line(&format!("#[cfg(feature = {feature:?})]"));
        }
    }

    fn json_impl(&self, w: &mut CodeWriter, message: &Message) {
        let name = &message.rust_name;
        self.json_attribute(w);
        let header = format!("impl protoc_rs_runtime::json::JsonMessage for {name}");
        w.block(&header, |w| match special_json(message) {
            Some(special) => special_json_methods(w, &special),
            None => json_methods(w, message),
        });
        self.json_attribute(w);
        let header = format!("impl protoc_rs_runtime::json::serde::Serialize for {name}");
        w.block(&header, |w| {
            w.block("fn serialize<S: protoc_rs_runtime::json::serde::Serializer>(&self, serializer: S) -> ::core::result::Result<S::Ok, S::Error>", |w| {
                w.line("protoc_rs_runtime::json::serialize(self, serializer)");
            });
        });
        self.json_attribute(w);
        let header =
            format!("impl<'de> protoc_rs_runtime::json::serde::Deserialize<'de> for {name}");
        w.block(&header, |w| {
            w.block("fn deserialize<D: protoc_rs_runtime::json::serde::Deserializer<'de>>(deserializer: D) -> ::core::result::Result<Self, D::Error>", |w| {
                w.line("protoc_rs_runtime::json::deserialize(deserializer)");
            });
        });
    }

    /// Function that adds all types of a package to a registry for JSON.
    fn register_types(&self, w: &mut CodeWriter, files: &[FileId]) {
        let pool = self.model.pool;
        let mut calls = Vec::new();
        for file in files {
            let top = Scope {
                file: *file,
                message: None,
            };
            for message in messages_of(pool, *file) {
                let path = self.model.message_path(message, &top);
                calls.push(format!("registry.add_message::<{path}>();"));
            }
            for element in pool.elements(*file) {
                let Element::Field(id) = element else {
                    continue;
                };
                if !pool[id].is_extension {
                    continue;
                }
                let extension = self.model.extension(id);
                let mut path = self.model.modules(pool[id].extension_scope);
                path.push(extension.rust_name);
                let path = path.join("::");
                calls.push(format!(
                    "registry.add_extension({:?}, &{path});",
                    extension.extendee
                ));
            }
        }
        if !self.options.json || calls.is_empty() {
            return;
        }
        w.line("/// Adds the messages and extensions of this package, for JSON.");
        self.json_attribute(w);
        let header = "pub fn register_types(registry: &mut protoc_rs_runtime::json::TypeRegistry)";
        w.block(header, |w| {
            for call in calls {
                w.line(&call);
            }
        });
    }

    // Enums and extensions

    fn enumeration(&self, w: &mut CodeWriter, id: EnumId) {
        let node = &self.model.pool[id];
        let rust_name = to_upper_camel(&node.name);
        let variants = self.model.variants(id);
        w.line("#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord)]");
        w.line("#[repr(i32)]");
        w.block(&format!("pub enum {rust_name}"), |w| {
            for variant in &variants {
                w.line(&format!("{} = {},", variant.rust_name, variant.number));
            }
        });
        let header = format!("impl protoc_rs_runtime::Enumeration for {rust_name}");
        w.block(&header, |w| {
            if node.full_name == "google.protobuf.NullValue" {
                w.line("const IS_NULL_VALUE: bool = true;");
            }
            w.block(
                "fn from_i32(value: i32) -> ::core::option::Option<Self>",
                |w| {
                    w.block("match value", |w| {
                        for variant in &variants {
                            let (number, name) = (variant.number, &variant.rust_name);
                            w.line(&format!(
                                "{number} => ::core::option::Option::Some(Self::{name}),"
                            ));
                        }
                        w.line("_ => ::core::option::Option::None,");
                    });
                },
            );
            w.block("fn to_i32(&self) -> i32", |w| w.line("*self as i32"));
            w.block("fn proto_name(&self) -> &'static str", |w| {
                w.block("match self", |w| {
                    for variant in &variants {
                        let name = variant.proto_names.first();
                        w.line(&format!(
                            "Self::{} => {:?},",
                            variant.rust_name,
                            name.map_or("", String::as_str)
                        ));
                    }
                });
            });
            w.block(
                "fn from_proto_name(name: &str) -> ::core::option::Option<Self>",
                |w| {
                    w.block("match name", |w| {
                        for variant in &variants {
                            let names = variant.proto_names.iter();
                            let names: Vec<String> =
                                names.map(|name| format!("{name:?}")).collect();
                            w.line(&format!(
                                "{} => ::core::option::Option::Some(Self::{}),",
                                names.join(" | "),
                                variant.rust_name
                            ));
                        }
                        w.line("_ => ::core::option::Option::None,");
                    });
                },
            );
            json_enum_names(w, &variants);
            w.block("fn default_value() -> Self", |w| {
                if let Some(first) = variants.first() {
                    w.line(&format!("Self::{}", first.rust_name));
                }
            });
        });
    }

    fn extension(&self, w: &mut CodeWriter, id: FieldId) {
        let extension = self.model.extension(id);
        let field = &extension.field;
        let (codec, number) = (&field.value.codec, field.number);
        let (name, full_name) = (&extension.rust_name, &extension.full_name);
        w.line(&format!(
            "/// Extension `{full_name}` (field {number}) of `{}`.",
            extension.extendee
        ));
        if let Shape::Repeated { is_packed } = field.shape {
            w.line(&format!("pub static {name}: protoc_rs_runtime::extension::RepeatedExtension<{codec}> = protoc_rs_runtime::extension::RepeatedExtension::new({number}, {full_name:?}, {is_packed});"));
            return;
        }
        let default = match &field.default_value {
            Some(default) => format!("|| {}", default.owned),
            None => "::core::default::Default::default".to_string(),
        };
        w.line(&format!("pub static {name}: protoc_rs_runtime::extension::Extension<{codec}> = protoc_rs_runtime::extension::Extension::new({number}, {full_name:?}, {default});"));
    }
}

/// Methods for enums with names that are only for JSON.
fn json_enum_names(w: &mut CodeWriter, variants: &[EnumVariant]) {
    if variants.iter().all(|variant| variant.json_names.is_empty()) {
        return;
    }
    w.block("fn json_name(&self) -> &'static str", |w| {
        w.block("match self", |w| {
            for variant in variants {
                if let Some(name) = variant.json_names.first() {
                    w.line(&format!("Self::{} => {name:?},", variant.rust_name));
                }
            }
            w.line("_ => self.proto_name(),");
        });
    });
    let header = "fn from_json_name(name: &str) -> ::core::option::Option<Self>";
    w.block(header, |w| {
        w.block("match name", |w| {
            for variant in variants {
                for name in &variant.json_names {
                    w.line(&format!(
                        "{name:?} => ::core::option::Option::Some(Self::{}),",
                        variant.rust_name
                    ));
                }
            }
            w.line("_ => Self::from_proto_name(name),");
        });
    });
}

/// Whether code is for messages or for views.
#[derive(Clone, Copy, PartialEq)]
enum Side {
    Owned,
    View,
}

fn owned_type(field: &Field) -> String {
    let value = &field.value.owned;
    match &field.shape {
        Shape::Implicit => value.clone(),
        Shape::Optional => format!("::core::option::Option<{value}>"),
        Shape::Message => format!("protoc_rs_runtime::MessageField<{value}>"),
        Shape::Repeated { .. } => format!("::std::vec::Vec<{value}>"),
        Shape::Map { key } => {
            format!("::std::collections::BTreeMap<{}, {value}>", key.owned)
        }
    }
}

fn view_type(field: &Field) -> String {
    let value = &field.value.view;
    match &field.shape {
        Shape::Implicit => value.clone(),
        Shape::Optional => format!("::core::option::Option<{value}>"),
        Shape::Message => format!("::core::option::Option<::std::boxed::Box<{value}>>"),
        Shape::Repeated { .. } => format!("::std::vec::Vec<{value}>"),
        Shape::Map { key } => format!("::std::vec::Vec<({}, {value})>", key.view),
    }
}

/// Names of the fields and oneofs of the struct.
fn field_names(message: &Message) -> impl Iterator<Item = &str> {
    let fields = message.fields.iter().map(|field| field.rust_name.as_str());
    fields.chain(message.oneofs.iter().map(|oneof| oneof.rust_name.as_str()))
}

fn debug_impl(w: &mut CodeWriter, message: &Message) {
    let name = &message.rust_name;
    w.block(&format!("impl ::std::fmt::Debug for {name}"), |w| {
        w.block(
            "fn fmt(&self, f: &mut ::std::fmt::Formatter<'_>) -> ::std::fmt::Result",
            |w| {
                w.line(&format!("let mut s = f.debug_struct(\"{name}\");"));
                for field in field_names(message) {
                    w.line(&format!("s.field(\"{field}\", &self.{field});"));
                }
                w.line("s.finish()");
            },
        );
    });
}

fn default_impl(w: &mut CodeWriter, message: &Message) {
    let header = format!("impl ::core::default::Default for {}", message.rust_name);
    w.block(&header, |w| {
        w.block("fn default() -> Self", |w| {
            w.block("Self", |w| {
                for field in field_names(message) {
                    w.line(&format!("{field}: ::core::default::Default::default(),"));
                }
                w.line("_cached_size: protoc_rs_runtime::CachedSize::new(),");
                w.line("_unknown_fields: protoc_rs_runtime::UnknownFields::new(),");
            });
        });
    });
}

/// Methods for the fields with a default in the schema.
fn default_accessors(w: &mut CodeWriter, message: &Message) {
    let fields = message.fields.iter();
    let mut accessors = Vec::new();
    for field in fields {
        let Some(default) = &field.default_value else {
            continue;
        };
        let name = &field.rust_name;
        let method = name.trim_start_matches("r#");
        let (return_type, value) = match &default.borrowed {
            Some((borrowed_type, value)) => (
                *borrowed_type,
                format!("self.{name}.as_deref().unwrap_or({value})"),
            ),
            None => (
                field.value.owned.as_str(),
                format!("self.{name}.unwrap_or({})", default.owned),
            ),
        };
        accessors.push((
            format!(
                "/// The value of `{}`, or the default of the schema.",
                field.proto_name
            ),
            format!("pub fn {method}_or_default(&self) -> {return_type}"),
            value,
        ));
    }
    if accessors.is_empty() {
        return;
    }
    w.block(&format!("impl {}", message.rust_name), |w| {
        for (comment, header, value) in accessors {
            w.line(&comment);
            w.block(&header, |w| w.line(&value));
        }
    });
}

fn default_instance_impl(w: &mut CodeWriter, message: &Message) {
    let name = &message.rust_name;
    let header = format!("unsafe impl protoc_rs_runtime::DefaultInstance for {name}");
    w.block(&header, |w| {
        w.block("fn default_instance() -> &'static Self", |w| {
            w.line(&format!(
                "static INSTANCE: ::std::sync::OnceLock<{name}> = ::std::sync::OnceLock::new();"
            ));
            w.line("INSTANCE.get_or_init(::core::default::Default::default)");
        });
    });
}

fn oneof_enums(w: &mut CodeWriter, oneof: &Oneof) {
    w.line("#[derive(Clone, PartialEq, Debug)]");
    w.block(&format!("pub enum {}", oneof.type_name), |w| {
        for field in &oneof.fields {
            w.line(&format!("{}({}),", field.variant, field.definition.owned));
        }
    });
    w.blank();
    w.line("#[derive(Debug, PartialEq)]");
    w.block(&format!("pub enum {}<'a>", oneof.view_name), |w| {
        for field in &oneof.fields {
            w.line(&format!("{}({}),", field.variant, field.definition.view));
        }
        if has_lifetime_variant(oneof) {
            // The lifetime has to be used. This variant cannot be made.
            w.line("#[doc(hidden)]");
            w.line("_Lifetime(::core::convert::Infallible, ::std::marker::PhantomData<&'a ()>),");
        }
    });
    w.blank();
}

/// Whether no value of the view uses its lifetime.
fn has_lifetime_variant(oneof: &Oneof) -> bool {
    let mut fields = oneof.fields.iter();
    fields.all(|field| field.definition.is_same_in_views())
}

enum Operation {
    Size,
    Write,
}

/// Call of the function that sizes or writes a field.
fn field_call(field: &Field, operation: Operation) -> String {
    let (number, name, codec) = (field.number, &field.rust_name, &field.value.codec);
    let value = match field.shape {
        Shape::Message => format!("self.{name}.as_option()"),
        _ => format!("&self.{name}"),
    };
    let kind = match field.shape {
        Shape::Implicit => "implicit",
        Shape::Optional | Shape::Message | Shape::Repeated { is_packed: false } => "values",
        Shape::Repeated { is_packed: true } => "packed",
        Shape::Map { .. } => "map",
    };
    let codecs = match &field.shape {
        Shape::Map { key } => format!("{}, {codec}", key.codec),
        _ => codec.clone(),
    };
    match operation {
        Operation::Size => {
            format!("protoc_rs_runtime::field::{kind}_size::<{codecs}>({number}, {value})")
        }
        Operation::Write => {
            format!("protoc_rs_runtime::field::write_{kind}::<{codecs}>({number}, {value}, buf)")
        }
    }
}

/// Does something with the value `v` of the field that is set, for each oneof.
fn for_each_variant(
    w: &mut CodeWriter,
    message: &Message,
    side: Side,
    action: impl Fn(&Field) -> String,
) {
    for oneof in &message.oneofs {
        let header = format!(
            "if let ::core::option::Option::Some(oneof) = &self.{}",
            oneof.rust_name
        );
        w.block(&header, |w| {
            w.block("match oneof", |w| {
                for field in &oneof.fields {
                    let path = variant_path(message, oneof, field, side);
                    w.line(&format!("{path}(v) => {},", action(&field.field)));
                }
                w.line("_ => {}");
            });
        });
    }
}

fn variant_path(message: &Message, oneof: &Oneof, field: &OneofField, side: Side) -> String {
    let enum_name = match side {
        Side::Owned => &oneof.type_name,
        Side::View => &oneof.view_name,
    };
    format!("{}::{enum_name}::{}", message.module, field.variant)
}

/// The `match` that reads the field `field`.
fn merge_arms(w: &mut CodeWriter, message: &Message, side: Side) {
    w.block("match field_number", |w| {
        for field in &message.fields {
            w.line(&format!(
                "{} => {},",
                field.number,
                merge_call(field, side)
            ));
        }
        for oneof in &message.oneofs {
            for field in &oneof.fields {
                let path = variant_path(message, oneof, field, side);
                let codec = codec(&field.field, side);
                w.line(&format!(
                    "{} => field.one_of::<{codec}, _>(&mut self.{}, |oneof| match oneof {{ {path}(v) => ::core::option::Option::Some(v), _ => ::core::option::Option::None }}, {path}),",
                    field.field.number, oneof.rust_name
                ));
            }
        }
        w.line("_ => field.unknown(),");
    });
}

fn codec(field: &Field, side: Side) -> &str {
    match side {
        Side::Owned => &field.value.codec,
        Side::View => &field.value.view_codec,
    }
}

fn merge_call(field: &Field, side: Side) -> String {
    let (name, codec) = (&field.rust_name, codec(field, side));
    match &field.shape {
        Shape::Implicit => format!("field.implicit::<{codec}>(&mut self.{name})"),
        Shape::Optional => format!("field.optional::<{codec}>(&mut self.{name})"),
        Shape::Message if side == Side::Owned => {
            format!("field.message::<{codec}>(&mut self.{name})")
        }
        Shape::Message => format!(
            "field.optional::<protoc_rs_runtime::codec::BoxedView<{codec}>>(&mut self.{name})"
        ),
        Shape::Repeated { .. } => format!("field.repeated::<{codec}>(&mut self.{name})"),
        Shape::Map { key } => {
            let key = match side {
                Side::Owned => &key.codec,
                Side::View => &key.view_codec,
            };
            format!("field.map::<{key}, {codec}>(&mut self.{name})")
        }
    }
}

fn required_check(w: &mut CodeWriter, message: &Message, side: Side) {
    let check = match side {
        Side::Owned => "protoc_rs_runtime::Message::check_required",
        Side::View => "protoc_rs_runtime::MessageView::check_required",
    };
    let header =
        "fn check_required(&self, missing: &mut protoc_rs_runtime::required::MissingFields)";
    w.block(header, |w| {
        for field in &message.fields {
            let (name, proto_name) = (&field.rust_name, &field.proto_name);
            if field.is_required {
                let is_missing = match field.shape {
                    Shape::Message if side == Side::Owned => "is_unset",
                    _ => "is_none",
                };
                let header = format!("if self.{name}.{is_missing}()");
                w.block(&header, |w| {
                    w.line(&format!("missing.add({proto_name:?});"))
                });
            }
            if !field.has_required_inside {
                continue;
            }
            let (method, values) = match (&field.shape, side) {
                (Shape::Repeated { .. }, _) => ("inside_repeated", format!("&self.{name}")),
                (Shape::Map { .. }, Side::Owned) => {
                    ("inside_repeated", format!("self.{name}.values()"))
                }
                (Shape::Map { .. }, Side::View) => (
                    "inside_repeated",
                    format!("self.{name}.iter().map(|(_, v)| v)"),
                ),
                (_, Side::Owned) => ("inside", format!("self.{name}.as_option()")),
                (_, Side::View) => ("inside", format!("self.{name}.as_deref()")),
            };
            w.line(&format!(
                "missing.{method}({proto_name:?}, {values}, |v, missing| {check}(v, missing));"
            ));
        }
        for_each_variant(w, message, side, |field| {
            if !field.has_required_inside {
                return "{}".to_string();
            }
            format!(
                "missing.inside({:?}, [&**v], |v, missing| {check}(v, missing))",
                field.proto_name
            )
        });
    });
}

fn into_owned_impl(w: &mut CodeWriter, message: &Message) {
    let (view, name) = (&message.view_name, &message.rust_name);
    let header = format!("impl<'a> ::core::convert::From<{view}<'a>> for {name}");
    w.block(&header, |w| {
        w.block(&format!("fn from(view: {view}<'a>) -> Self"), |w| {
            w.block("Self", |w| {
                for field in &message.fields {
                    w.line(&format!("{}: {},", field.rust_name, into_owned(field)));
                }
                for oneof in &message.oneofs {
                    let oneof_name = &oneof.rust_name;
                    w.line(&format!(
                        "{oneof_name}: view.{oneof_name}.map(|o| match o {{"
                    ));
                    w.indent();
                    for field in &oneof.fields {
                        let view = variant_path(message, oneof, field, Side::View);
                        let owned = variant_path(message, oneof, field, Side::Owned);
                        let value = field.definition.to_owned("v");
                        w.line(&format!("{view}(v) => {owned}({value}),"));
                    }
                    if has_lifetime_variant(oneof) {
                        let path = format!("{}::{}", message.module, oneof.view_name);
                        w.line(&format!("{path}::_Lifetime(never, _) => match never {{}},"));
                    }
                    w.dedent();
                    w.line("}),");
                }
                w.line("_cached_size: protoc_rs_runtime::CachedSize::new(),");
                w.line("_unknown_fields: protoc_rs_runtime::UnknownFields::new(),");
            });
        });
    });
}

/// Expression that turns a field of the variable `view` into an owned one.
fn into_owned(field: &Field) -> String {
    let (name, value) = (&field.rust_name, &field.value);
    let converted = value.to_owned("v");
    match &field.shape {
        Shape::Implicit => value.to_owned(&format!("view.{name}")),
        Shape::Optional | Shape::Repeated { .. } if value.is_same_in_views() => {
            format!("view.{name}")
        }
        Shape::Optional => format!("view.{name}.map(|v| {converted})"),
        Shape::Message => {
            format!("protoc_rs_runtime::MessageField::from(view.{name}.map(|v| (*v).into()))")
        }
        Shape::Repeated { .. } => {
            format!("view.{name}.into_iter().map(|v| {converted}).collect()")
        }
        Shape::Map { key } => {
            let key = key.to_owned("k");
            format!("view.{name}.into_iter().map(|(k, v)| ({key}, {converted})).collect()")
        }
    }
}

fn json_methods(w: &mut CodeWriter, message: &Message) {
    let header = "fn print_fields(&self, out: &mut protoc_rs_runtime::json::OutputFields) -> ::core::result::Result<(), protoc_rs_runtime::json::JsonError>";
    w.block(header, |w| {
        for field in &message.fields {
            let (name, codec) = (&field.rust_name, &field.value.codec);
            let call = match &field.shape {
                Shape::Implicit => format!("implicit::<{codec}>({}, &self.{name})", names(field)),
                Shape::Optional => {
                    format!(
                        "optional::<{codec}>({}, self.{name}.as_ref())",
                        names(field)
                    )
                }
                Shape::Message => {
                    format!(
                        "optional::<{codec}>({}, self.{name}.as_option())",
                        names(field)
                    )
                }
                Shape::Repeated { .. } => {
                    format!("repeated::<{codec}>({}, &self.{name})", names(field))
                }
                Shape::Map { key } => {
                    format!(
                        "map::<{}, {codec}>({}, &self.{name})",
                        key.codec,
                        names(field)
                    )
                }
            };
            w.line(&format!("out.{call}?;"));
        }
        for_each_variant(w, message, Side::Owned, |field| {
            let codec = &field.value.codec;
            let value = "::core::option::Option::Some(v)";
            format!("out.optional::<{codec}>({}, {value})?", names(field))
        });
        w.line("::core::result::Result::Ok(())");
    });
    let header = "fn merge_json_field(&mut self, field: &protoc_rs_runtime::json::InputField) -> ::core::result::Result<::core::option::Option<&'static str>, protoc_rs_runtime::json::JsonError>";
    w.block(header, |w| {
        w.block("let known = match field.name", |w| {
            for field in &message.fields {
                let (name, codec) = (&field.rust_name, &field.value.codec);
                let method = match &field.shape {
                    Shape::Implicit => format!("implicit::<{codec}>"),
                    Shape::Optional => format!("optional::<{codec}>"),
                    Shape::Message => format!("message::<{codec}>"),
                    Shape::Repeated { .. } => format!("repeated::<{codec}>"),
                    Shape::Map { key } => format!("map::<{}, {codec}>", key.codec),
                };
                json_arm(w, field, &format!("{method}(&mut self.{name})"));
            }
            for oneof in &message.oneofs {
                for field in &oneof.fields {
                    let path = variant_path(message, oneof, field, Side::Owned);
                    let (name, codec) = (&oneof.rust_name, &field.field.value.codec);
                    let call = format!("one_of::<{codec}, _>(&mut self.{name}, {path})");
                    json_arm(w, &field.field, &call);
                }
            }
            w.line("_ => ::core::option::Option::None,");
        });
        w.line(";");
        w.line("::core::result::Result::Ok(known)");
    });
}

/// Names of a field for JSON and in the source.
fn names(field: &Field) -> String {
    format!("[{:?}, {:?}]", field.json_name, field.proto_name)
}

fn json_arm(w: &mut CodeWriter, field: &Field, call: &str) {
    let (json_name, proto_name) = (&field.json_name, &field.proto_name);
    let pattern = if json_name == proto_name {
        format!("{json_name:?}")
    } else {
        format!("{json_name:?} | {proto_name:?}")
    };
    w.line(&format!(
        "{pattern} => {{ field.{call}?; ::core::option::Option::Some({json_name:?}) }}"
    ));
}

/// Code for messages with their own JSON format.
struct SpecialJson {
    null_is_value: bool,
    /// Expression with the JSON as `Result`.
    to_json: String,
    /// Statements that set the fields from `json`.
    merge_json: String,
}

fn special_json(message: &Message) -> Option<SpecialJson> {
    const PATH: &str = "protoc_rs_runtime::json::well_known";
    let name = message.full_name.strip_prefix("google.protobuf.")?;
    let (to_json, merge_json) = match name {
        "Timestamp" | "Duration" => {
            let kind = name.to_lowercase();
            (
                format!("{PATH}::{kind}_to_json(self.seconds, self.nanos)"),
                format!("(self.seconds, self.nanos) = {PATH}::{kind}_from_json(json)?;"),
            )
        }
        "FieldMask" => (
            format!("{PATH}::field_mask_to_json(&self.paths)"),
            format!("self.paths = {PATH}::field_mask_from_json(json)?;"),
        ),
        "DoubleValue" | "FloatValue" | "Int64Value" | "UInt64Value" | "Int32Value"
        | "UInt32Value" | "BoolValue" | "StringValue" | "BytesValue" => {
            let codec = &message.fields.first()?.value.codec;
            (
                format!("{PATH}::wrapper_to_json::<{codec}>(&self.value, options)"),
                format!("self.value = {PATH}::wrapper_from_json::<{codec}>(json, options)?;"),
            )
        }
        "Struct" => (
            format!("{PATH}::struct_to_json(&self.fields, options)"),
            format!("self.fields = {PATH}::struct_from_json(json, options)?;"),
        ),
        "ListValue" => (
            format!("{PATH}::list_to_json(&self.values, options)"),
            format!("self.values = {PATH}::list_from_json(json, options)?;"),
        ),
        "Value" => (
            format!(
                "match &self.kind {{
    ::core::option::Option::Some(value::Kind::NullValue(_)) => ::core::result::Result::Ok(protoc_rs_runtime::json::Json::Null),
    ::core::option::Option::Some(value::Kind::NumberValue(v)) => {PATH}::number_to_json(*v, options),
    ::core::option::Option::Some(value::Kind::StringValue(v)) => ::core::result::Result::Ok(protoc_rs_runtime::json::Json::String(v.clone())),
    ::core::option::Option::Some(value::Kind::BoolValue(v)) => ::core::result::Result::Ok(protoc_rs_runtime::json::Json::Bool(*v)),
    ::core::option::Option::Some(value::Kind::StructValue(v)) => protoc_rs_runtime::json::JsonMessage::to_json(&**v, options),
    ::core::option::Option::Some(value::Kind::ListValue(v)) => protoc_rs_runtime::json::JsonMessage::to_json(&**v, options),
    ::core::option::Option::None => ::core::result::Result::Err({PATH}::unset_value_error()),
}}"
            ),
            format!(
                "self.kind = ::core::option::Option::Some(match {PATH}::value_from_json(json, options)? {{
    {PATH}::ValueKind::Null => value::Kind::NullValue(::core::default::Default::default()),
    {PATH}::ValueKind::Number(v) => value::Kind::NumberValue(v),
    {PATH}::ValueKind::String(v) => value::Kind::StringValue(v),
    {PATH}::ValueKind::Bool(v) => value::Kind::BoolValue(v),
    {PATH}::ValueKind::Struct(v) => value::Kind::StructValue(::std::boxed::Box::new(v)),
    {PATH}::ValueKind::List(v) => value::Kind::ListValue(::std::boxed::Box::new(v)),
}});"
            ),
        ),
        "Any" => (
            format!("{PATH}::any_to_json(&self.type_url, &self.value, options)"),
            format!("(self.type_url, self.value) = {PATH}::any_from_json(json, options)?;"),
        ),
        _ => return None,
    };
    Some(SpecialJson {
        null_is_value: name == "Value",
        to_json,
        merge_json,
    })
}

fn special_json_methods(w: &mut CodeWriter, special: &SpecialJson) {
    w.line("const IS_SPECIAL: bool = true;");
    if special.null_is_value {
        w.line("const NULL_IS_VALUE: bool = true;");
    }
    let header = "fn to_json(&self, options: &protoc_rs_runtime::json::PrintOptions) -> ::core::result::Result<protoc_rs_runtime::json::Json, protoc_rs_runtime::json::JsonError>";
    w.block(header, |w| {
        for line in special.to_json.lines() {
            w.line(line);
        }
    });
    let header = "fn merge_json(&mut self, json: &protoc_rs_runtime::json::Json, options: &protoc_rs_runtime::json::ParseOptions) -> ::core::result::Result<(), protoc_rs_runtime::json::JsonError>";
    w.block(header, |w| {
        for line in special.merge_json.lines() {
            w.line(line);
        }
        w.line("::core::result::Result::Ok(())");
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use protoc_rs_schema::*;

    fn gen_source(fds: &FileDescriptorSet) -> String {
        let result = generate_rust_runtime(fds).unwrap();
        result.values().next().unwrap().clone()
    }

    #[test]
    fn test_simple_proto3_message() {
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some("test.proto".to_string()),
                package: Some("test".to_string()),
                syntax: Some("proto3".to_string()),
                message_type: vec![DescriptorProto {
                    name: Some("Person".to_string()),
                    field: vec![
                        FieldDescriptorProto {
                            name: Some("name".to_string()),
                            number: Some(1),
                            label: Some(FieldLabel::Optional),
                            r#type: Some(FieldType::String),
                            ..Default::default()
                        },
                        FieldDescriptorProto {
                            name: Some("id".to_string()),
                            number: Some(2),
                            label: Some(FieldLabel::Optional),
                            r#type: Some(FieldType::Int32),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let source = gen_source(&fds);

        // Runtime-backed struct (no prost derives)
        assert!(source.contains("pub struct Person"));
        assert!(source.contains("#[derive(Clone, PartialEq)]"));
        assert!(!source.contains("::prost::"));

        // Uses runtime types (fully-qualified)
        assert!(source.contains("pub name: ::std::string::String,"));
        assert!(source.contains("pub id: i32,"));
        assert!(source.contains("_cached_size: protoc_rs_runtime::CachedSize,"));
        assert!(source.contains("_unknown_fields: protoc_rs_runtime::UnknownFields,"));

        // Implements Message trait
        assert!(source.contains("impl protoc_rs_runtime::Message for Person"));
        assert!(source.contains("fn compute_size(&self) -> u32"));
        assert!(source.contains("fn write_to(&self, buf: &mut ::std::vec::Vec<u8>)"));
        assert!(source.contains("fn merge_field("));
    }

    #[test]
    fn test_enum_generates_enumeration_trait() {
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some("test.proto".to_string()),
                package: Some("test".to_string()),
                syntax: Some("proto3".to_string()),
                enum_type: vec![EnumDescriptorProto {
                    name: Some("Status".to_string()),
                    value: vec![
                        EnumValueDescriptorProto {
                            name: Some("STATUS_UNKNOWN".to_string()),
                            number: Some(0),
                            ..Default::default()
                        },
                        EnumValueDescriptorProto {
                            name: Some("STATUS_ACTIVE".to_string()),
                            number: Some(1),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let source = gen_source(&fds);
        assert!(source.contains("pub enum Status"));
        assert!(source.contains("impl protoc_rs_runtime::Enumeration for Status"));
        assert!(source.contains("fn from_i32(value: i32) -> ::core::option::Option<Self>"));
        assert!(source.contains("fn to_i32(&self) -> i32"));
        assert!(source.contains("fn proto_name(&self) -> &'static str"));
        assert!(source.contains("fn default_value() -> Self"));
    }

    #[test]
    fn test_message_field_uses_message_field_type() {
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some("test.proto".to_string()),
                package: Some("test".to_string()),
                syntax: Some("proto3".to_string()),
                message_type: vec![DescriptorProto {
                    name: Some("Outer".to_string()),
                    field: vec![FieldDescriptorProto {
                        name: Some("inner".to_string()),
                        number: Some(1),
                        label: Some(FieldLabel::Optional),
                        r#type: Some(FieldType::Message),
                        type_name: Some(".test.Outer.Inner".to_string()),
                        ..Default::default()
                    }],
                    nested_type: vec![DescriptorProto {
                        name: Some("Inner".to_string()),
                        field: vec![FieldDescriptorProto {
                            name: Some("value".to_string()),
                            number: Some(1),
                            label: Some(FieldLabel::Optional),
                            r#type: Some(FieldType::Int32),
                            ..Default::default()
                        }],
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let source = gen_source(&fds);
        // Message fields use MessageField<T>
        assert!(source.contains("pub inner: protoc_rs_runtime::MessageField<outer::Inner>,"));
    }

    #[test]
    fn test_enum_field_uses_enum_value() {
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some("test.proto".to_string()),
                package: Some("test".to_string()),
                syntax: Some("proto3".to_string()),
                message_type: vec![DescriptorProto {
                    name: Some("Msg".to_string()),
                    field: vec![FieldDescriptorProto {
                        name: Some("status".to_string()),
                        number: Some(1),
                        label: Some(FieldLabel::Optional),
                        r#type: Some(FieldType::Enum),
                        type_name: Some(".test.Status".to_string()),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                enum_type: vec![EnumDescriptorProto {
                    name: Some("Status".to_string()),
                    value: vec![EnumValueDescriptorProto {
                        name: Some("STATUS_UNKNOWN".to_string()),
                        number: Some(0),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let source = gen_source(&fds);
        // Enum fields use EnumValue<T> instead of i32
        assert!(source.contains("pub status: protoc_rs_runtime::EnumValue<Status>,"));
    }

    #[test]
    fn test_default_instance_impl() {
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some("test.proto".to_string()),
                package: Some("test".to_string()),
                syntax: Some("proto3".to_string()),
                message_type: vec![DescriptorProto {
                    name: Some("Msg".to_string()),
                    field: vec![FieldDescriptorProto {
                        name: Some("value".to_string()),
                        number: Some(1),
                        label: Some(FieldLabel::Optional),
                        r#type: Some(FieldType::Int32),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let source = gen_source(&fds);
        assert!(source.contains("unsafe impl protoc_rs_runtime::DefaultInstance for Msg"));
        assert!(source.contains("OnceLock"));
    }

    #[test]
    fn test_oneof_generation() {
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some("test.proto".to_string()),
                package: Some("test".to_string()),
                syntax: Some("proto3".to_string()),
                message_type: vec![DescriptorProto {
                    name: Some("Msg".to_string()),
                    field: vec![
                        FieldDescriptorProto {
                            name: Some("text".to_string()),
                            number: Some(1),
                            label: Some(FieldLabel::Optional),
                            r#type: Some(FieldType::String),
                            oneof_index: Some(0),
                            ..Default::default()
                        },
                        FieldDescriptorProto {
                            name: Some("number".to_string()),
                            number: Some(2),
                            label: Some(FieldLabel::Optional),
                            r#type: Some(FieldType::Int32),
                            oneof_index: Some(0),
                            ..Default::default()
                        },
                    ],
                    oneof_decl: vec![OneofDescriptorProto {
                        name: Some("content".to_string()),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let source = gen_source(&fds);
        assert!(source.contains("pub enum Content"));
        assert!(source.contains("Text(::std::string::String)"));
        assert!(source.contains("Number(i32)"));
        assert!(source.contains("pub content: ::core::option::Option<msg::Content>,"));
    }

    #[test]
    fn test_repeated_field() {
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some("test.proto".to_string()),
                package: Some("test".to_string()),
                syntax: Some("proto3".to_string()),
                message_type: vec![DescriptorProto {
                    name: Some("Msg".to_string()),
                    field: vec![FieldDescriptorProto {
                        name: Some("items".to_string()),
                        number: Some(1),
                        label: Some(FieldLabel::Repeated),
                        r#type: Some(FieldType::Int32),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let source = gen_source(&fds);
        assert!(source.contains("pub items: ::std::vec::Vec<i32>,"));
    }

    #[test]
    fn test_map_field() {
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some("test.proto".to_string()),
                package: Some("test".to_string()),
                syntax: Some("proto3".to_string()),
                message_type: vec![DescriptorProto {
                    name: Some("Msg".to_string()),
                    field: vec![FieldDescriptorProto {
                        name: Some("metadata".to_string()),
                        number: Some(1),
                        label: Some(FieldLabel::Repeated),
                        r#type: Some(FieldType::Message),
                        type_name: Some(".test.Msg.MetadataEntry".to_string()),
                        ..Default::default()
                    }],
                    nested_type: vec![DescriptorProto {
                        name: Some("MetadataEntry".to_string()),
                        field: vec![
                            FieldDescriptorProto {
                                name: Some("key".to_string()),
                                number: Some(1),
                                label: Some(FieldLabel::Optional),
                                r#type: Some(FieldType::String),
                                ..Default::default()
                            },
                            FieldDescriptorProto {
                                name: Some("value".to_string()),
                                number: Some(2),
                                label: Some(FieldLabel::Optional),
                                r#type: Some(FieldType::Int32),
                                ..Default::default()
                            },
                        ],
                        options: Some(MessageOptions {
                            map_entry: Some(true),
                            ..Default::default()
                        }),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let source = gen_source(&fds);
        assert!(source.contains("::std::collections::BTreeMap<::std::string::String, i32>"));
        assert!(!source.contains("MetadataEntry"));
    }

    #[test]
    fn test_view_types_generated() {
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some("test.proto".to_string()),
                package: Some("test".to_string()),
                syntax: Some("proto3".to_string()),
                message_type: vec![DescriptorProto {
                    name: Some("Person".to_string()),
                    field: vec![
                        FieldDescriptorProto {
                            name: Some("name".to_string()),
                            number: Some(1),
                            label: Some(FieldLabel::Optional),
                            r#type: Some(FieldType::String),
                            ..Default::default()
                        },
                        FieldDescriptorProto {
                            name: Some("id".to_string()),
                            number: Some(2),
                            label: Some(FieldLabel::Optional),
                            r#type: Some(FieldType::Int32),
                            ..Default::default()
                        },
                        FieldDescriptorProto {
                            name: Some("data".to_string()),
                            number: Some(3),
                            label: Some(FieldLabel::Optional),
                            r#type: Some(FieldType::Bytes),
                            ..Default::default()
                        },
                    ],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        let source = gen_source(&fds);

        // View struct uses borrowed types
        assert!(source.contains("pub struct PersonView<'a>"));
        assert!(source.contains("pub name: &'a str,"));
        assert!(source.contains("pub data: &'a [u8],"));
        assert!(source.contains("pub id: i32,")); // scalars stay owned

        // Implements MessageView
        assert!(
            source.contains("impl<'a> protoc_rs_runtime::view::MessageView<'a> for PersonView<'a>")
        );

        // PhantomData for unused lifetime
        assert!(source.contains("PhantomData"));
    }

    fn source_of<'s>(sources: &'s HashMap<String, String>, name: &str) -> &'s str {
        sources.get(name).unwrap()
    }

    struct TwoFiles;

    impl protoc_rs_analyzer::FileResolver for TwoFiles {
        fn resolve(&self, name: &str) -> Option<String> {
            let text = match name {
                "a.proto" => {
                    r#"
                    syntax = "proto3";
                    package one.a;
                    import "b.proto";
                    message Request { one.b.Outer.Inner inner = 1; two.Other other = 2; }
                    service Search { rpc Find(Request) returns (one.b.Outer); }
                    "#
                }
                "b.proto" => {
                    r#"
                    syntax = "proto3";
                    package one.b;
                    import public "c.proto";
                    message Outer { message Inner { int32 id = 1; } }
                    "#
                }
                "c.proto" => {
                    r#"
                    syntax = "proto3";
                    package two;
                    message Other {}
                    "#
                }
                _ => return None,
            };
            Some(text.to_string())
        }
    }

    #[test]
    fn types_of_other_packages_have_paths_through_the_parent_modules() {
        // Arrange
        let fds = protoc_rs_analyzer::analyze_files(&["a.proto"], &TwoFiles).unwrap();

        // Act
        let sources = generate_rust_runtime(&fds).unwrap();

        // Assert
        let source = source_of(&sources, "one.a.rs");
        assert!(source.contains("MessageField<super::b::outer::Inner>"));
        assert!(source.contains("MessageField<super::super::two::Other>"));
        assert!(source.contains("super::b::Outer, ServiceError"), "{source}");
    }

    #[test]
    fn views_get_another_name_if_theirs_is_taken() {
        // Arrange
        let source = r#"
            syntax = "proto3";
            package p;
            message Role { oneof kind { int32 a = 1; } enum KindView { ZERO = 0; } }
            enum RoleView { NONE = 0; }
            message Holder { Role role = 1; }
        "#;
        let fds = protoc_rs_analyzer::analyze(source).unwrap();

        // Act
        let sources = generate_rust_runtime(&fds).unwrap();

        // Assert
        let source = source_of(&sources, "p.rs");
        assert!(source.contains("pub enum RoleView {"));
        assert!(source.contains("pub struct RoleBorrowedView<'a> {"));
        assert!(source.contains(
            "pub role: ::core::option::Option<::std::boxed::Box<RoleBorrowedView<'a>>>,"
        ));
        assert!(source.contains("pub kind: ::core::option::Option<role::KindBorrowedView<'a>>,"));
    }

    #[test]
    fn json_code_can_depend_on_a_cargo_feature() {
        // Arrange
        let source = r#"syntax = "proto3"; package p; message M { int32 a = 1; }"#;
        let fds = protoc_rs_analyzer::analyze(source).unwrap();
        let options = RuntimeCodeGenOptions {
            json: true,
            json_feature: Some("json".to_string()),
        };

        // Act
        let sources = generate_rust_runtime_with_options(&fds, &options).unwrap();

        // Assert: one impl for each trait and the function for the registry.
        let source = source_of(&sources, "p.rs");
        assert_eq!(source.matches("#[cfg(feature = \"json\")]").count(), 4);
        assert!(source.contains("registry.add_message::<M>();"));
    }

    #[test]
    fn files_with_errors_are_rejected() {
        // Arrange: a field with a type that does not exist.
        let fds = FileDescriptorSet {
            file: vec![FileDescriptorProto {
                name: Some("test.proto".to_string()),
                message_type: vec![DescriptorProto {
                    name: Some("M".to_string()),
                    field: vec![FieldDescriptorProto {
                        name: Some("a".to_string()),
                        number: Some(1),
                        label: Some(FieldLabel::Optional),
                        type_name: Some(".Missing".to_string()),
                        ..Default::default()
                    }],
                    ..Default::default()
                }],
                ..Default::default()
            }],
            ..Default::default()
        };

        // Act
        let error = generate_rust_runtime(&fds).unwrap_err();

        // Assert
        assert!(error.to_string().contains("Missing"), "{error}");
    }
}
