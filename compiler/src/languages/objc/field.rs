//! Fields of messages.

use crate::analyzer::pool::{Field, FieldId, FileId, OneofId, ValueKind};
use crate::generator::{call, sub, Printer, Sub};
use crate::languages::objc::comments::CommentStyle;
use crate::languages::objc::context::{class_reference, class_reference_declaration, Context};
use crate::languages::objc::field_types::{
    data_type, default_value, flags_expression, generic_value_member, has_nonzero_default,
    is_object, map_fields,
};
use crate::languages::objc::names::{is_bundled_file, is_init_name, is_retained_name};
use crate::schema::FieldType;
use std::collections::{BTreeMap, BTreeSet, HashSet};

/// The variables that the templates of a field use.
struct Variables(BTreeMap<&'static str, String>);

impl Variables {
    fn set(&mut self, key: &'static str, value: impl ToString) {
        self.0.insert(key, value.to_string());
    }

    fn get(&self, key: &str) -> &str {
        self.0.get(key).map_or("", String::as_str)
    }

    fn to_subs(&self) -> Vec<Sub<'static>> {
        let variables = self.0.iter();
        variables.map(|(key, value)| sub(*key, value)).collect()
    }
}

pub struct FieldGenerator<'a> {
    context: &'a Context<'a>,
    pub id: FieldId,
    pub field: &'a Field,
    variables: Variables,
    /// The oneof the field is in, unless it was made for `optional`.
    oneof: Option<OneofId>,
    /// Whether the runtime cannot guess the name in text format.
    has_custom_text_name: bool,
    /// The value of the entries if the field is a map.
    map_value: Option<Box<FieldGenerator<'a>>>,
}

impl<'a> FieldGenerator<'a> {
    pub fn new(context: &'a Context<'a>, id: FieldId) -> Self {
        let pool = context.pool;
        let field = &pool[id];
        let name = context.names.field(id);
        let text_name = context.names.text_format_field(id);
        let map = map_fields(pool, id);
        let mut generator = Self {
            context,
            id,
            field,
            variables: Variables(BTreeMap::new()),
            oneof: field.containing_oneof.filter(|id| !pool.is_synthetic(*id)),
            has_custom_text_name: text_name != context.names.undo_field_name(&name, id),
            map_value: map.map(|(_, value)| Box::new(Self::new(context, value))),
        };
        generator.set_common_variables(&name);
        generator.set_type_variables();
        if let Some((key, _)) = map {
            generator.set_map_variables(&pool[key]);
        }
        generator
    }

    fn set_common_variables(&mut self, name: &str) {
        let field = self.field;
        let names = self.context.names;
        let capitalized_name = names.capitalized_field(self.id);
        let containing_type = field.containing_type;
        let class = containing_type.map(|id| names.class(id));
        let class = class.unwrap_or_default();
        let options = field.settings.options.as_ref();
        let deprecated = options.and_then(|options| options.deprecated);
        let deprecated =
            self.context
                .deprecated_attribute(deprecated, &field.full_name, field.file);
        let is_retained = self.is_pointer() && is_retained_name(name);

        let variables = &mut self.variables;
        variables.set("name", name);
        variables.set("hazzer_name", format!("has{capitalized_name}"));
        let number_name = format!("{class}_FieldNumber_{capitalized_name}");
        variables.set("field_number_name", number_name);
        variables.set("capitalized_name", capitalized_name);
        variables.set("field_number", field.number);
        variables.set("property_type", names.field_type(self.id, true));
        variables.set("storage_type", names.field_type(self.id, false));
        variables.set("field_type", data_type(field.kind()));
        variables.set("deprecated_attribute", deprecated);
        variables.set("default", default_value(names, field));
        variables.set("default_name", generic_value_member(field));
        variables.set("dataTypeSpecific_name", "clazz");
        variables.set("dataTypeSpecific_value", "Nil");
        let offset = format!("(uint32_t)offsetof({class}__storage_, {name})");
        variables.set("storage_offset_value", offset);
        variables.set("storage_offset_comment", "");
        let storage_attribute = match is_retained {
            true => " NS_RETURNS_NOT_RETAINED",
            false => "",
        };
        variables.set("storage_attribute", storage_attribute);
        variables.set("owning_message_class", class);

        let flags = [
            ("GPBFieldRepeated", field.is_repeated()),
            ("GPBFieldRequired", field.is_required()),
            ("GPBFieldPacked", field.is_packed()),
            ("GPBFieldHasDefaultValue", field.has_default_value),
            ("GPBFieldTextFormatNameCustom", self.has_custom_text_name),
            (
                "GPBFieldClearHasIvarOnZero",
                !field.is_repeated() && !field.has_presence(),
            ),
        ];
        self.set_flags(&flags);
    }

    fn set_flags(&mut self, flags: &[(&str, bool)]) {
        let flags = flags.iter().filter(|(_, is_set)| *is_set);
        let flags: Vec<&str> = flags.map(|(flag, _)| *flag).collect();
        let expression = flags_expression("GPBFieldFlags", "GPBFieldNone", &flags);
        self.variables.set("fieldflags", expression);
    }

    fn set_type_variables(&mut self) {
        let names = self.context.names;
        if let Some(id) = self.field.enum_type {
            let name = names.enumeration(id);
            let descriptor_function = format!("{name}_EnumDescriptor");
            self.variables.set("dataTypeSpecific_name", "enumDescFunc");
            self.variables
                .set("dataTypeSpecific_value", descriptor_function);
            if self.context.options.headers_use_forward_declarations
                && !self.field.is_repeated()
                && self.is_unbundled_import(self.context.pool[id].file)
            {
                // Only this form can name an enum that is declared but not
                // defined.
                self.variables.set("property_type", format!("enum {name} "));
            }
            self.variables.set("enum_name", name);
        } else if let Some(id) = self.field.message_type.filter(|_| self.map_value.is_none()) {
            let class = names.class(id);
            self.variables
                .set("dataTypeSpecific_value", class_reference(&class));
            self.variables.set("msg_type", class);
        }
    }

    /// Maps are described by the type of their values.
    fn set_map_variables(&mut self, key: &Field) {
        let Some(value) = &self.map_value else {
            return;
        };
        let copied = [
            "field_type",
            "default",
            "default_name",
            "dataTypeSpecific_name",
            "dataTypeSpecific_value",
        ];
        for name in copied {
            self.variables.set(name, value.variables.get(name));
        }
        let has_default = value.field.has_default_value;
        let key_flag = format!("GPBFieldMapKey{}", data_type(key.kind()));
        self.set_flags(&[
            (&key_flag, true),
            ("GPBFieldTextFormatNameCustom", self.has_custom_text_name),
            ("GPBFieldHasDefaultValue", has_default),
        ]);
    }

    /// Whether the property is a pointer to an object.
    fn is_pointer(&self) -> bool {
        self.field.is_repeated() || is_object(self.field.kind())
    }

    /// Whether the value is stored in a bit of its own instead of a member.
    fn is_single_bool(&self) -> bool {
        !self.field.is_repeated() && self.field.kind() == FieldType::Bool
    }

    /// The field, or its value if it is a map.
    fn value(&self) -> &FieldGenerator<'a> {
        self.map_value.as_deref().unwrap_or(self)
    }

    /// Whether another file, which is not part of the runtime library, has
    /// to be imported for something.
    fn is_unbundled_import(&self, file: FileId) -> bool {
        file != self.field.file && !is_bundled_file(&self.context.pool[file])
    }

    pub fn name(&self) -> &str {
        self.variables.get("name")
    }

    pub fn has_custom_text_name(&self) -> bool {
        self.has_custom_text_name
    }

    pub fn has_nonzero_default(&self) -> bool {
        has_nonzero_default(self.context.pool, self.field)
    }

    /// Assigns bits in the storage of the message and returns how many bits
    /// are used after that.
    pub fn assign_bits(&mut self, mut used: usize) -> usize {
        if self.field.is_repeated() || self.oneof.is_some() {
            self.variables.set("has_index", "GPBNoHasBit");
        } else {
            self.variables.set("has_index", used);
            used += 1;
        }
        if self.is_single_bool() {
            self.variables.set("storage_offset_value", used);
            let comment = "  // Stored in _has_storage_ to save space.";
            self.variables.set("storage_offset_comment", comment);
            used += 1;
        }
        used
    }

    /// Makes fields of a oneof refer to it. Negative numbers mark oneofs.
    pub fn set_oneof_index_base(&mut self, base: usize) {
        if let Some(oneof) = self.oneof {
            let index = self.context.pool[oneof].index + base;
            self.variables.set("has_index", format!("-{index}"));
        }
    }

    pub fn oneof(&self) -> Option<OneofId> {
        self.oneof
    }

    /// Adds what the header has to declare before the property.
    pub fn add_forward_declarations(
        &self,
        includes_imported_types: bool,
        declarations: &mut BTreeSet<String>,
    ) {
        let pool = self.context.pool;
        let value = self.value();
        let is_needed = |file: FileId| includes_imported_types && self.is_unbundled_import(file);
        if let Some(id) = value.field.message_type {
            // Messages can come in any order within a file.
            let file = pool[id].file;
            if file == self.field.file || is_needed(file) {
                let class = value.variables.get("msg_type");
                declarations.insert(format!("@class {class};"));
            }
        } else if let Some(id) = value.field.enum_type {
            // Collections do not refer to the type of their enums.
            if !self.field.is_repeated() && is_needed(pool[id].file) {
                let name = self.variables.get("enum_name");
                declarations.insert(format!("GPB_ENUM_FWD_DECLARE({name});"));
            }
        }
    }

    /// Adds the classes that the description of the field refers to.
    pub fn add_class_references(&self, declarations: &mut BTreeSet<String>) {
        let value = self.value();
        if value.field.message_type.is_some() {
            let class = value.variables.get("msg_type");
            declarations.insert(class_reference_declaration(class));
        }
    }

    /// Adds the file that has the type of the field if it is another one.
    pub fn add_needed_files(&self, files: &mut HashSet<FileId>) {
        let pool = self.context.pool;
        let field = self.value().field;
        let message_file = field.message_type.map(|id| pool[id].file);
        let enum_file = field.enum_type.map(|id| pool[id].file);
        let file = message_file.or(enum_file);
        files.extend(file.filter(|file| *file != self.field.file));
    }

    pub fn write_number_constant(&self, p: &mut Printer) {
        p.emit(
            self.variables.to_subs(),
            "$field_number_name$ = $field_number$,\n",
        );
    }

    pub fn write_storage(&self, p: &mut Printer) {
        if !self.is_single_bool() {
            p.emit(self.variables.to_subs(), "$storage_type$$name$;\n");
        }
    }

    pub fn write_property(&self, p: &mut Printer) {
        p.push_variables(self.variables.to_subs());
        self.context
            .comments
            .write(p, &self.field.path, CommentStyle::Normal);
        let is_string = self.field.value_kind() == ValueKind::String;
        if self.field.is_repeated() {
            self.write_collection_comment(p);
            p.emit(
                vec![],
                r#"
                  @property(nonatomic, readwrite, strong, null_resettable) $property_type$$name$$storage_attribute$$ deprecated_attribute$;
                  /** The number of items in @c $name$ without causing the container to be created. */
                  @property(nonatomic, readonly) NSUInteger $name$_Count$ deprecated_attribute$;
                "#,
            );
        } else if self.is_pointer() {
            let ownership = if is_string { "copy" } else { "strong" };
            p.emit(
                vec![sub("ownership", ownership)],
                r#"
                  @property(nonatomic, readwrite, $ownership$, null_resettable) $property_type$$name$$storage_attribute$$ deprecated_attribute$;
                "#,
            );
            if self.field.has_presence() {
                p.emit(vec![], "/** Test to see if @c $name$ has been set. */\n");
            }
        } else {
            p.emit(
                vec![],
                r#"
                  @property(nonatomic, readwrite) $property_type$$name$$ deprecated_attribute$;
                "#,
            );
        }
        if self.field.has_presence() {
            p.emit(
                vec![],
                r#"
                  @property(nonatomic, readwrite) BOOL $hazzer_name$$ deprecated_attribute$;
                "#,
            );
        }
        if self.is_pointer() && is_init_name(self.name()) {
            // Otherwise the compiler takes the getter for an initializer.
            p.emit(
                vec![],
                r#"
                  - ($property_type$)$name$ GPB_METHOD_FAMILY_NONE$ deprecated_attribute$;
                "#,
            );
        }
        p.emit(vec![], "\n");
        p.pop_variables();
    }

    /// Tells the type of the enums in a collection, which its class does not
    /// show.
    fn write_collection_comment(&self, p: &mut Printer) {
        let value = self.value();
        if value.field.enum_type.is_none() {
            return;
        }
        let verb = match self.map_value {
            Some(_) => "values are",
            None => "contains",
        };
        p.emit(
            vec![
                sub("verb", verb),
                sub("value_enum_name", value.variables.get("enum_name")),
            ],
            "// |$name$| $verb$ |$value_enum_name$|\n",
        );
    }

    pub fn write_property_implementation(&self, p: &mut Printer) {
        let template = if self.field.is_repeated() {
            "@dynamic $name$, $name$_Count;\n"
        } else if self.field.has_presence() {
            "@dynamic $hazzer_name$, $name$;\n"
        } else {
            "@dynamic $name$;\n"
        };
        p.emit(self.variables.to_subs(), template);
    }

    /// Writes an item of the list that describes the fields to the runtime.
    pub fn write_description(&self, p: &mut Printer, includes_default: bool) {
        let mut variables = self.variables.to_subs();
        variables.push(sub("prefix", if includes_default { ".core" } else { "" }));
        variables.push(call("maybe_default", |p| {
            if includes_default {
                p.emit(vec![], ".defaultValue.$default_name$ = $default$,\n");
            }
        }));
        p.emit(
            variables,
            r#"
              {
                $maybe_default$,
                $prefix$.name = "$name$",
                $prefix$.dataTypeSpecific.$dataTypeSpecific_name$ = $dataTypeSpecific_value$,
                $prefix$.number = $field_number_name$,
                $prefix$.hasIndex = $has_index$,
                $prefix$.offset = $storage_offset_value$,$storage_offset_comment$
                $prefix$.flags = $fieldflags$,
                $prefix$.dataType = GPBDataType$field_type$,
              },
            "#,
        );
    }

    /// Whether the field can have values that its enum does not know.
    fn has_raw_value(&self) -> bool {
        let enum_type = self.field.enum_type;
        !self.field.is_repeated() && enum_type.is_some_and(|id| !self.context.pool[id].is_closed())
    }

    pub fn write_function_declarations(&self, p: &mut Printer) {
        if !self.has_raw_value() {
            return;
        }
        p.emit(
            self.variables.to_subs(),
            r#"
              /**
               * Fetches the raw value of a @c $owning_message_class$'s @c $name$ property, even
               * if the value was not defined by the enum at the time the code was generated.
               **/
              int32_t $owning_message_class$_$capitalized_name$_RawValue($owning_message_class$ *message);
              /**
               * Sets the raw value of an @c $owning_message_class$'s @c $name$ property, allowing
               * it to be set to a value that was not defined by the enum at the time the code
               * was generated.
               **/
              void Set$owning_message_class$_$capitalized_name$_RawValue($owning_message_class$ *message, int32_t value);
            "#,
        );
        p.emit(vec![], "\n");
    }

    pub fn write_function_implementations(&self, p: &mut Printer) {
        if !self.has_raw_value() {
            return;
        }
        p.emit(
            self.variables.to_subs(),
            r#"
              int32_t $owning_message_class$_$capitalized_name$_RawValue($owning_message_class$ *message) {
                GPBDescriptor *descriptor = [$owning_message_class$ descriptor];
                GPBFieldDescriptor *field = [descriptor fieldWithNumber:$field_number_name$];
                return GPBGetMessageRawEnumField(message, field);
              }

              void Set$owning_message_class$_$capitalized_name$_RawValue($owning_message_class$ *message, int32_t value) {
                GPBDescriptor *descriptor = [$owning_message_class$ descriptor];
                GPBFieldDescriptor *field = [descriptor fieldWithNumber:$field_number_name$];
                GPBSetMessageRawEnumField(message, field, value);
              }
            "#,
        );
        p.emit(vec![], "\n");
    }
}
