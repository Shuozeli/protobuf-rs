//! What the code for all kinds of fields has in common.

use crate::analyzer::pool::{DescriptorPool, Element, Field, FieldId, FileId, OneofId};
use crate::generator::{sub, Printer, Sub};
use crate::languages::csharp::defaults::{default_value, needs_initial_value};
use crate::languages::csharp::doc_comment::write_doc_comment;
use crate::languages::csharp::map_field::MapField;
use crate::languages::csharp::message_field::MessageField;
use crate::languages::csharp::names::{
    camel_case, class_name, enum_class_name, oneof_case_name, pascal_case, private_name,
    property_name, real_oneof,
};
use crate::languages::csharp::primitive_field::PrimitiveField;
use crate::languages::csharp::repeated_field::RepeatedField;
use crate::languages::csharp::wrapper_field::WrapperField;
use crate::languages::csharp::{Context, CODE_ATTRIBUTES, OBSOLETE_ATTRIBUTE};
use crate::schema::wire::encode_varint;
use crate::schema::{FieldType, WireType};

const WRAPPERS_FILE: &str = "google/protobuf/wrappers.proto";

/// Code for a field of a message. Templates can use the variables of
/// [`FieldInfo`], and `maybe_ref_input` or `maybe_ref_output` where the code
/// reads or writes.
pub(crate) trait FieldGenerator {
    fn info(&self) -> &FieldInfo<'_>;
    fn write_members(&self, printer: &mut Printer);
    fn write_cloning(&self, printer: &mut Printer);
    fn write_merging(&self, printer: &mut Printer);
    fn write_parsing(&self, printer: &mut Printer);
    fn write_serialization(&self, printer: &mut Printer);
    fn write_size(&self, printer: &mut Printer);
    fn write_equals(&self, printer: &mut Printer);
    fn write_hash(&self, printer: &mut Printer);
}

/// Whether the field is a message from `wrappers.proto`, which becomes a
/// value that can be null.
pub(crate) fn is_wrapper(pool: &DescriptorPool, field: &Field) -> bool {
    field.kind() == FieldType::Message
        && field
            .message_type
            .is_some_and(|message| pool[pool[message].file].name == WRAPPERS_FILE)
}

/// Wrapper types need a field.
pub(crate) fn check_wrapper_types(pool: &DescriptorPool, file: FileId) -> Result<(), String> {
    for element in pool.elements(file) {
        let Element::Field(id) = element else {
            continue;
        };
        let field = &pool[id];
        if is_wrapper(pool, field) && wrapped_field(pool, field).is_none() {
            return Err(format!(
                "{}: the wrapper type has no fields.",
                field.full_name
            ));
        }
    }
    Ok(())
}

fn wrapped_field(pool: &DescriptorPool, field: &Field) -> Option<FieldId> {
    let message = field.message_type?;
    pool[message].fields.first().copied()
}

/// Whether there are `Has` and `Clear` members. Messages can be compared with
/// null instead.
pub(crate) fn supports_presence_api(field: &Field) -> bool {
    field.kind() != FieldType::Message && field.has_presence()
}

fn is_nullable(field: &Field) -> bool {
    field.is_repeated()
        || matches!(
            field.kind(),
            FieldType::Message | FieldType::Group | FieldType::String | FieldType::Bytes
        )
}

/// Whether a bit tells if the field is set.
pub(crate) fn requires_presence_bit(pool: &DescriptorPool, field: FieldId) -> bool {
    let node = &pool[field];
    supports_presence_api(node)
        && !is_nullable(node)
        && !node.is_extension
        && real_oneof(pool, field).is_none()
}

fn type_name(context: Context, field: FieldId) -> String {
    let pool = context.pool;
    let field = &pool[field];
    let name = match field.kind() {
        FieldType::Enum => {
            return field
                .enum_type
                .map_or(String::new(), |id| enum_class_name(pool, id))
        }
        FieldType::Message | FieldType::Group => {
            let wrapped = wrapped_field(pool, field).filter(|_| is_wrapper(pool, field));
            return match wrapped {
                Some(wrapped) => {
                    let name = type_name(context, wrapped);
                    let is_class = is_nullable(&pool[wrapped]);
                    let suffix = if is_class {
                        context.nullable_annotation()
                    } else {
                        "?"
                    };
                    name + suffix
                }
                None => field
                    .message_type
                    .map_or(String::new(), |id| class_name(pool, id)),
            };
        }
        FieldType::Double => "double",
        FieldType::Float => "float",
        FieldType::Int64 | FieldType::Sfixed64 | FieldType::Sint64 => "long",
        FieldType::Uint64 | FieldType::Fixed64 => "ulong",
        FieldType::Int32 | FieldType::Sfixed32 | FieldType::Sint32 => "int",
        FieldType::Uint32 | FieldType::Fixed32 => "uint",
        FieldType::Bool => "bool",
        FieldType::String => "string",
        FieldType::Bytes => "pb::ByteString",
    };
    name.to_string()
}

/// Name of the type in methods such as `ReadInt32`.
fn capitalized_type_name(field_type: FieldType) -> &'static str {
    match field_type {
        FieldType::Enum => "Enum",
        FieldType::Message => "Message",
        FieldType::Group => "Group",
        FieldType::Double => "Double",
        FieldType::Float => "Float",
        FieldType::Int64 => "Int64",
        FieldType::Uint64 => "UInt64",
        FieldType::Int32 => "Int32",
        FieldType::Fixed64 => "Fixed64",
        FieldType::Fixed32 => "Fixed32",
        FieldType::Bool => "Bool",
        FieldType::String => "String",
        FieldType::Bytes => "Bytes",
        FieldType::Uint32 => "UInt32",
        FieldType::Sfixed32 => "SFixed32",
        FieldType::Sfixed64 => "SFixed64",
        FieldType::Sint32 => "SInt32",
        FieldType::Sint64 => "SInt64",
    }
}

pub(crate) fn make_tag(number: i32, wire_type: WireType) -> u32 {
    (number as u32) << 3 | wire_type as u32
}

/// The bytes of a tag as arguments of `WriteRawTag`.
fn tag_bytes(tag: u32) -> String {
    let mut bytes = Vec::new();
    encode_varint(u64::from(tag), &mut bytes);
    let bytes: Vec<String> = bytes.iter().map(u8::to_string).collect();
    bytes.join(", ")
}

fn tag_size(tag: u32) -> usize {
    let mut bytes = Vec::new();
    encode_varint(u64::from(tag), &mut bytes);
    bytes.len()
}

/// A field with the variables for its templates.
pub(crate) struct FieldInfo<'a> {
    pub(crate) context: Context<'a>,
    pub(crate) id: FieldId,
    pub(crate) field: &'a Field,
    /// The oneof the field is in, unless it was made for proto3 `optional`.
    pub(crate) oneof: Option<OneofId>,
    /// Type of the field, or of the field in a wrapper message.
    pub(crate) value_type: FieldType,
    /// Whether the C# type of the value is not a class.
    pub(crate) is_value_type: bool,
    variables: Vec<(&'static str, String)>,
}

impl<'a> FieldInfo<'a> {
    /// `presence_index` is the number of the bit that tells if the field is
    /// set.
    fn new(context: Context<'a>, id: FieldId, presence_index: Option<usize>) -> Self {
        let pool = context.pool;
        let field = &pool[id];
        let wrapped = wrapped_field(pool, field).filter(|_| is_wrapper(pool, field));
        let value_type = pool[wrapped.unwrap_or(id)].kind();
        let mut info = Self {
            context,
            id,
            field,
            oneof: real_oneof(pool, id),
            value_type,
            is_value_type: !matches!(value_type, FieldType::String | FieldType::Bytes),
            variables: Vec::new(),
        };
        info.add_names();
        info.add_tags();
        info.add_default_value(wrapped);
        info.add_presence_checks(presence_index);
        let codec = info.codec(wrapped);
        info.add("codec", codec);
        info
    }

    fn add(&mut self, name: &'static str, value: impl ToString) {
        self.variables.push((name, value.to_string()));
    }

    /// The value of a variable that has been added before.
    pub(crate) fn variable(&self, name: &str) -> &str {
        let mut variables = self.variables.iter();
        variables
            .find(|(known, _)| *known == name)
            .map_or("", |(_, value)| value)
    }

    fn add_names(&mut self) {
        let (context, id) = (self.context, self.id);
        let pool = context.pool;
        self.add("access_level", "public");
        self.add("property_name", property_name(pool, id));
        self.add("name", private_name(pool, id));
        self.add("descriptor_name", &self.field.name);
        self.add("type_name", type_name(context, id));
        self.add(
            "capitalized_type_name",
            capitalized_type_name(self.field.kind()),
        );
        self.add("number", self.field.number);
        self.add("nrt_annotation", context.nullable_annotation());
        if let Some(message) = self.field.containing_type {
            self.add("extended_type", class_name(pool, message));
        }
        if let Some(oneof) = self.oneof {
            self.add("oneof_name", camel_case(&pool[oneof].name));
            self.add("oneof_property_name", pascal_case(&pool[oneof].name));
            self.add("oneof_case_name", oneof_case_name(pool, id));
        }
    }

    fn add_tags(&mut self) {
        let field = self.field;
        let wire_type = match field.is_packed() {
            true => WireType::LengthDelimited,
            false => field.kind().wire_type(),
        };
        let tag = make_tag(field.number, wire_type);
        let is_group = field.kind() == FieldType::Group;
        self.add("tag", tag);
        self.add("tag_bytes", tag_bytes(tag));
        self.add("tag_size", tag_size(tag) * if is_group { 2 } else { 1 });
        if is_group {
            let end_tag = make_tag(field.number, WireType::EndGroup);
            self.add("end_tag", end_tag);
            self.add("end_tag_bytes", tag_bytes(end_tag));
        }
    }

    fn add_default_value(&mut self, wrapped: Option<FieldId>) {
        let default = default_value(self.context.pool, wrapped.unwrap_or(self.id));
        let has_presence = supports_presence_api(self.field);
        let initial_value = match needs_initial_value(&self.field.default_value) && !has_presence {
            true => format!(" = {default}"),
            false => String::new(),
        };
        // Fields without presence use the literal in place of a constant.
        let access = match self.field.has_presence() {
            true => self.variable("property_name").to_string() + "DefaultValue",
            false => default.clone(),
        };
        self.add("default_value", default);
        self.add("initial_value", initial_value);
        self.add("default_value_access", access);
    }

    fn add_presence_checks(&mut self, presence_index: Option<usize>) {
        let name = self.variable("name");
        let property = self.variable("property_name");
        let is_set = if supports_presence_api(self.field) {
            format!("Has{property}")
        } else if self.oneof.is_some() {
            format!(
                "{}Case_ == {}OneofCase.{}",
                self.variable("oneof_name"),
                self.variable("oneof_property_name"),
                self.variable("oneof_case_name")
            )
        } else if self.field.message_type.is_some() {
            format!("{name}_ != null")
        } else if self.is_value_type {
            format!("{property} != {}", self.variable("default_value"))
        } else {
            format!("{property}.Length != 0")
        };
        let is_not_set = match supports_presence_api(self.field) {
            true => format!("!{is_set}"),
            false => format!("{name}_ == null"),
        };
        self.add("has_property_check", is_set);
        self.add("has_not_property_check", is_not_set);
        if let Some(index) = presence_index {
            self.add("has_bits", format!("_hasBits{}", index / 32));
            self.add("has_bit", 1i32 << (index % 32));
        }
    }

    /// The object that reads and writes values with their tag.
    fn codec(&self, wrapped: Option<FieldId>) -> String {
        let tag = self.variable("tag");
        let type_name = self.variable("type_name");
        let default = match self.field.is_repeated() {
            true => String::new(),
            false => format!(", {}", self.variable("default_value")),
        };
        let arguments = match self.field.kind() {
            _ if wrapped.is_some() => match (wrapped, self.is_value_type) {
                (Some(wrapped), true) => {
                    let name = self::type_name(self.context, wrapped);
                    format!("StructWrapper<{name}>({tag})")
                }
                _ => format!("ClassWrapper<{type_name}>({tag})"),
            },
            FieldType::Enum => {
                format!("Enum({tag}, x => (int) x, x => ({type_name}) x{default})")
            }
            FieldType::Message => format!("Message({tag}, {type_name}.Parser)"),
            FieldType::Group => {
                let end_tag = self.variable("end_tag");
                format!("Group({tag}, {end_tag}, {type_name}.Parser)")
            }
            kind => format!("{}({tag}{default})", capitalized_type_name(kind)),
        };
        format!("pb::FieldCodec.For{arguments}")
    }

    pub(crate) fn variables(&self) -> Vec<Sub<'_>> {
        let variables = self.variables.iter();
        variables.map(|(name, value)| sub(*name, value)).collect()
    }

    fn is_deprecated(&self) -> bool {
        let options = self.field.settings.options.as_ref();
        let message = self.field.message_type.map(|id| &self.context.pool[id]);
        let message = message.filter(|_| self.field.kind() == FieldType::Message);
        let message_options = message.and_then(|message| message.settings.options.as_ref());
        options.is_some_and(|options| options.deprecated == Some(true))
            || message_options.is_some_and(|options| options.deprecated == Some(true))
    }

    pub(crate) fn write_doc_comment(&self, printer: &mut Printer) {
        write_doc_comment(self.context, printer, Element::Field(self.id));
    }

    fn write_deprecation(&self, printer: &mut Printer) {
        if self.is_deprecated() {
            printer.print(&[], OBSOLETE_ATTRIBUTE);
        }
    }

    pub(crate) fn write_member_attributes(&self, printer: &mut Printer) {
        self.write_deprecation(printer);
        printer.print(&[], CODE_ATTRIBUTES);
    }

    /// Members that tell if a field in a oneof is set, and clear it.
    pub(crate) fn write_oneof_presence_members(&self, printer: &mut Printer) {
        if !supports_presence_api(self.field) {
            return;
        }
        printer.print(
            &[],
            "/// <summary>Gets whether the \"$descriptor_name$\" field is set</summary>\n",
        );
        self.write_member_attributes(printer);
        printer.print(
            &[],
            r#"$access_level$ bool Has$property_name$ {
  get { return $oneof_name$Case_ == $oneof_property_name$OneofCase.$oneof_case_name$; }
}
/// <summary> Clears the value of the oneof if it's currently set to "$descriptor_name$" </summary>
"#,
        );
        self.write_member_attributes(printer);
        printer.print(
            &[],
            r#"$access_level$ void Clear$property_name$() {
  if ($has_property_check$) {
    Clear$oneof_property_name$();
  }
}
"#,
        );
    }

    /// The property of a repeated field or map.
    pub(crate) fn write_collection_property(&self, printer: &mut Printer, collection_type: &str) {
        self.write_doc_comment(printer);
        self.write_member_attributes(printer);
        printer.print(
            &[("collection_type", collection_type)],
            r#"$access_level$ $collection_type$ $property_name$ {
  get { return $name$_; }
}
"#,
        );
    }
}

pub(crate) fn create_field_generator<'a>(
    context: Context<'a>,
    id: FieldId,
    presence_index: Option<usize>,
) -> Box<dyn FieldGenerator + 'a> {
    let info = FieldInfo::new(context, id, presence_index);
    if context.pool.is_map(id) {
        Box::new(MapField::new(info))
    } else if info.field.is_repeated() {
        Box::new(RepeatedField { info })
    } else if is_wrapper(context.pool, info.field) {
        Box::new(WrapperField { info })
    } else if info.field.message_type.is_some() {
        Box::new(MessageField { info })
    } else {
        Box::new(PrimitiveField { info })
    }
}

/// Writes the static member for an extension.
pub(crate) fn write_extension(context: Context, printer: &mut Printer, id: FieldId) {
    let info = FieldInfo::new(context, id, None);
    info.write_doc_comment(printer);
    info.write_deprecation(printer);
    let class = match info.field.is_repeated() {
        true => "RepeatedExtension",
        false => "Extension",
    };
    printer.with_variables(info.variables(), |printer| {
        printer.print(
            &[("class", class)],
            r#"$access_level$ static readonly pb::$class$<$extended_type$, $type_name$> $property_name$ =
  new pb::$class$<$extended_type$, $type_name$>($number$, $codec$);
"#,
        );
    });
}

/// Type and codec of the key or the value of a map.
pub(crate) fn map_entry_types(info: &FieldInfo, index: usize) -> (String, String) {
    let entry = info.field.message_type.map(|id| &info.context.pool[id]);
    let Some(field) = entry.and_then(|entry| entry.fields.get(index)) else {
        return Default::default();
    };
    let info = FieldInfo::new(info.context, *field, None);
    let variable = |name| info.variable(name).to_string();
    (variable("type_name"), variable("codec"))
}
