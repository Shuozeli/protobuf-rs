//! Extensions.

use crate::analyzer::features::compile_defaults;
use crate::analyzer::pool::{self, Element, FieldId, ValueKind};
use crate::generator::{sub, to_base64, Printer};
use crate::schema::{DescriptorMessage, Edition, FeatureSet, FieldType};

use crate::languages::cpp::context::Context;
use crate::languages::cpp::field_traits::primitive_type;
use crate::languages::cpp::variable::{self, variable, Variable};

/// Writes the code of one extension.
pub struct ExtensionGenerator<'c> {
    context: &'c Context<'c>,
    id: FieldId,
    variables: Vec<Variable>,
}

impl<'c> ExtensionGenerator<'c> {
    pub fn new(context: &'c Context<'c>, id: FieldId) -> Self {
        let node = &context.pool[id];
        let message_type = node.message_type.map(|id| context.qualified_class_name(id));
        let enum_type = node.enum_type.map(|id| context.qualified_enum_name(id));
        let repeated = if node.is_repeated() { "Repeated" } else { "" };
        let type_traits = match (node.value_kind(), &message_type, &enum_type) {
            (_, Some(message), _) => format!("{repeated}MessageTypeTraits< {message} >"),
            (_, _, Some(name)) => format!("{repeated}EnumTypeTraits< {name}>"),
            (ValueKind::String, ..) => format!("{repeated}StringTypeTraits"),
            (kind, ..) => format!("{repeated}PrimitiveTypeTraits< {} >", primitive_type(kind)),
        };
        let extendee = node.containing_type;
        let extendee = extendee.map(|id| context.qualified_class_name(id));
        let scoped_name = context.extension_name(id);
        let name = scoped_name.rsplit("::").next().unwrap_or_default();
        let is_checked = node.kind() != FieldType::String || node.requires_utf8_validation();
        let field_type = if is_checked {
            node.kind()
        } else {
            FieldType::Bytes
        };
        let variables = vec![
            variable("extendee", extendee.unwrap_or_default()),
            variable("type_traits", type_traits),
            variable("name", name),
            variable("constant_name", context.field_constant(id)),
            variable("field_type", field_type as i32),
            variable("repeated", node.is_repeated()),
            variable("packed", node.is_packed()),
            variable("scoped_name", &scoped_name),
            variable("number", node.number),
            variable("message_type", message_type.unwrap_or_default()),
            variable("enum_name", enum_type.unwrap_or_default()),
        ];
        Self {
            context,
            id,
            variables,
        }
    }

    /// Whether the extension is declared in a message.
    pub fn is_scoped(&self) -> bool {
        self.node().extension_scope.is_some()
    }

    fn node(&self) -> &'c pool::Field {
        &self.context.pool[self.id]
    }

    /// Writes the defaults of an extension of `google.protobuf.FeatureSet`.
    pub fn write_feature_defaults(&self, p: &mut Printer) {
        let node = self.node();
        let pool = self.context.pool;
        let extendee = node.containing_type.map(|id| pool[id].full_name.as_str());
        let Some(message) = node.message_type else {
            return;
        };
        if extendee != Some(FeatureSet::FULL_NAME) {
            return;
        }
        let Ok(defaults) = compile_defaults(pool, &[self.id], Edition::PROTO2, Edition::V2026)
        else {
            return;
        };
        p.emit(
            vec![
                sub("defaults", to_base64(&defaults.to_bytes())),
                sub("extension_type", self.context.qualified_class_name(message)),
                sub("function_name", "GetFeatureSetDefaultsData"),
            ],
            r#"
            namespace internal {
            template <>
            inline ::absl::string_view $function_name$<$extension_type$>() {
              static constexpr char kDefaults[] = "$defaults$";
              return kDefaults;
            }
            }  // namespace internal
            "#,
        );
    }

    pub fn write_declaration(&self, p: &mut Printer) {
        let is_scoped = self.is_scoped();
        let export = &self.context.options.dllexport_decl;
        let id_qualifier = if is_scoped {
            "static".to_string()
        } else if export.is_empty() {
            "extern".to_string()
        } else {
            format!("{export} extern")
        };
        let annotation = || self.context.annotation(Element::Field(self.id), None);
        let annotations = vec![("name", annotation()), ("constant_name", annotation())];
        p.push_variables(variable::to_subs(&self.variables));
        p.with_annotations(annotations, |p| {
            p.emit(
                vec![
                    sub("constant_qualifier", if is_scoped { "static" } else { "" }),
                    sub("id_qualifier", id_qualifier),
                ],
                r#"
                inline $constant_qualifier $constexpr int $constant_name$ = $number$;
                $id_qualifier$ $pbi$::ExtensionIdentifier<
                    $extendee$, $pbi$::$type_traits$, $field_type$, $packed$>($name$);
                "#,
            );
        });
        p.pop_variables();
    }

    pub fn write_definition(&self, p: &mut Printer) {
        let context = self.context;
        variable::with(p, &self.variables, |p| match self.node().value_kind() {
            ValueKind::String => {
                let name = context.extension_name(self.id).replace("::", "_");
                p.emit(
                    vec![
                        sub("default_str", format!("{name}_default")),
                        sub("default_val", context.default_value(self.id)),
                    ],
                    r#"
                    const std::string $default_str$($default_val$);
                    PROTOBUF_CONSTINIT$ dllexport_decl$
                        PROTOBUF_ATTRIBUTE_INIT_PRIORITY2 ::_pbi::ExtensionIdentifier<
                            $extendee$, ::_pbi::$type_traits$, $field_type$, $packed$>
                            $scoped_name$($constant_name$, $default_str$);
                    "#,
                );
            }
            ValueKind::Message => {
                let message = self.node().message_type;
                let globals = message.map(|id| context.qualified_globals_name(id));
                p.emit(
                    vec![sub("globals_name", globals.unwrap_or_default())],
                    r#"
                    PROTOBUF_CONSTINIT$ dllexport_decl$
                        PROTOBUF_ATTRIBUTE_INIT_PRIORITY2 ::_pbi::ExtensionIdentifier<
                            $extendee$, ::_pbi::$type_traits$, $field_type$, $packed$>
                            $scoped_name$($constant_name$, &$globals_name$);
                    "#,
                );
            }
            _ => {
                p.emit(
                    vec![sub("default_val", context.default_value(self.id))],
                    r#"
                    PROTOBUF_CONSTINIT$ dllexport_decl$
                        PROTOBUF_ATTRIBUTE_INIT_PRIORITY2 ::_pbi::ExtensionIdentifier<
                            $extendee$, ::_pbi::$type_traits$, $field_type$, $packed$>
                            $scoped_name$($constant_name$, $default_val$);
                    "#,
                );
            }
        });
    }

    pub fn write_registration(&self, p: &mut Printer) {
        variable::with(p, &self.variables, |p| match self.node().value_kind() {
            ValueKind::Enum => {
                p.emit(
                    vec![],
                    r#"
                    ::_pbi::ExtensionSet::RegisterEnumExtension(
                        ::_pbi::MessageTraits<$extendee$>::class_data(), $number$,
                        $field_type$, $repeated$, $packed$,
                        $enum_name$_internal_data_),
                    "#,
                );
            }
            ValueKind::Message => {
                p.emit(
                    vec![],
                    r#"
                    ::_pbi::ExtensionSet::RegisterMessageExtension(
                        ::_pbi::MessageTraits<$extendee$>::class_data(), $number$,
                        $field_type$, $repeated$, $packed$,
                        ::_pbi::MessageTraits<$message_type$>::class_data(),
                        nullptr, ::_pbi::LazyAnnotation::kUndefined),
                    "#,
                );
            }
            _ => {
                p.emit(
                    vec![sub("is_utf8", self.node().requires_utf8_validation())],
                    r#"
                    ::_pbi::ExtensionSet::RegisterExtension(
                        ::_pbi::MessageTraits<$extendee$>::class_data(), $number$,
                        $field_type$, $repeated$, $packed$, /*is_utf8=*/$is_utf8$),
                    "#,
                );
            }
        });
    }
}
