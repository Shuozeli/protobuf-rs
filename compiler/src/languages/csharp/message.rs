//! Message classes.

use crate::analyzer::pool::{Element, MessageId, OneofId};
use crate::generator::{sub, Printer, Sub};
use crate::languages::csharp::doc_comment::write_doc_comment;
use crate::languages::csharp::enums::write_enum;
use crate::languages::csharp::field::{
    create_field_generator, make_tag, requires_presence_bit, write_extension, FieldGenerator,
};
use crate::languages::csharp::names::{
    camel_case, class_name, oneof_case_name, pascal_case, reflection_class_name,
};
use crate::languages::csharp::{Context, CODE_ATTRIBUTES, OBSOLETE_ATTRIBUTE};
use crate::schema::WireType;

const DESCRIPTOR_FILES: [&str; 2] = [
    "google/protobuf/descriptor.proto",
    "net/proto2/proto/descriptor.proto",
];

const EXTENSION_METHODS: &str = r#"public TValue GetExtension<TValue>(pb::Extension<$class_name$, TValue> extension) {
  return pb::ExtensionSet.Get(ref _extensions, extension);
}
public pbc::RepeatedField<TValue>$nrt_annotation$ GetExtension<TValue>(pb::RepeatedExtension<$class_name$, TValue> extension) {
  return pb::ExtensionSet.Get(ref _extensions, extension);
}
public pbc::RepeatedField<TValue> GetOrInitializeExtension<TValue>(pb::RepeatedExtension<$class_name$, TValue> extension) {
  return pb::ExtensionSet.GetOrInitialize(ref _extensions, extension);
}
public void SetExtension<TValue>(pb::Extension<$class_name$, TValue> extension, TValue value) {
  pb::ExtensionSet.Set(ref _extensions, extension, value);
}
public bool HasExtension<TValue>(pb::Extension<$class_name$, TValue> extension) {
  return pb::ExtensionSet.Has(ref _extensions, extension);
}
public void ClearExtension<TValue>(pb::Extension<$class_name$, TValue> extension) {
  pb::ExtensionSet.Clear(ref _extensions, extension);
}
public void ClearExtension<TValue>(pb::RepeatedExtension<$class_name$, TValue> extension) {
  pb::ExtensionSet.Clear(ref _extensions, extension);
}

"#;

type FieldBox<'a> = Box<dyn FieldGenerator + 'a>;
type WriteField<'a> = fn(&(dyn FieldGenerator + 'a), &mut Printer);

fn write_field<'a>(printer: &mut Printer, field: &FieldBox<'a>, write: WriteField<'a>) {
    let field = field.as_ref();
    printer.with_variables(field.info().variables(), |printer| write(field, printer));
}

struct MessageGenerator<'a> {
    context: Context<'a>,
    id: MessageId,
    /// In the order of the source.
    fields: Vec<FieldBox<'a>>,
    /// Without those made for proto3 `optional` fields.
    oneofs: Vec<OneofId>,
    presence_bits: usize,
    has_extension_ranges: bool,
}

/// Writes the class for a message and everything in it.
pub(crate) fn write_message(context: Context, printer: &mut Printer, id: MessageId) {
    let generator = MessageGenerator::new(context, id);
    printer.with_variables(generator.variables(), |printer| generator.write(printer));
}

impl<'a> MessageGenerator<'a> {
    fn new(context: Context<'a>, id: MessageId) -> Self {
        let pool = context.pool;
        let node = &pool[id];
        let with_bit = node.fields.iter().copied();
        let mut with_bit: Vec<_> = with_bit
            .filter(|field| requires_presence_bit(pool, *field))
            .collect();
        with_bit.sort_by_key(|field| pool[*field].number);
        let fields = node.fields.iter().map(|field| {
            let presence_index = with_bit.iter().position(|other| other == field);
            create_field_generator(context, *field, presence_index)
        });
        let oneofs = node.oneofs.iter().copied();
        Self {
            context,
            id,
            fields: fields.collect(),
            oneofs: oneofs.filter(|oneof| !pool.is_synthetic(*oneof)).collect(),
            presence_bits: with_bit.len(),
            has_extension_ranges: !node.extension_ranges.is_empty(),
        }
    }

    fn variables(&self) -> Vec<Sub<'static>> {
        let pool = self.context.pool;
        let node = &pool[self.id];
        let index = node.path.last().copied().unwrap_or_default();
        let descriptor = match node.containing_type {
            Some(parent) => {
                let parent = class_name(pool, parent);
                format!("{parent}.Descriptor.NestedTypes[{index}]")
            }
            None => {
                let class = reflection_class_name(pool, node.file);
                format!("{class}.Descriptor.MessageTypes[{index}]")
            }
        };
        vec![
            sub("class_name", &node.name),
            sub("access_level", self.context.access_level()),
            sub("nrt_annotation", self.context.nullable_annotation()),
            sub("descriptor_accessor", descriptor),
        ]
    }

    fn oneof_variables(&self, oneof: OneofId) -> Vec<Sub<'static>> {
        let name = &self.context.pool[oneof].name;
        vec![
            sub("name", camel_case(name)),
            sub("property_name", pascal_case(name)),
            sub("original_name", name),
        ]
    }

    fn presence_words(&self) -> std::ops::Range<usize> {
        0..self.presence_bits.div_ceil(32)
    }

    fn fields_by_number(&self) -> Vec<&FieldBox<'a>> {
        let mut fields: Vec<_> = self.fields.iter().collect();
        fields.sort_by_key(|field| field.info().field.number);
        fields
    }

    fn write(&self, printer: &mut Printer) {
        self.write_class_start(printer);
        printer.indent();
        self.write_static_members(printer);
        printer.print(
            &[],
            r#"public $class_name$() {
  OnConstruction();
}

partial void OnConstruction();

"#,
        );
        self.write_cloning(printer);
        self.write_fields(printer);
        for oneof in &self.oneofs {
            self.write_oneof(printer, *oneof);
        }
        self.write_equality(printer);
        self.write_serialization(printer);
        self.write_merging(printer);
        if self.has_extension_ranges {
            printer.print(&[], EXTENSION_METHODS);
        }
        self.write_nested_types(printer);
        self.write_extensions(printer);
        printer.outdent();
        printer.print(&[], "}\n\n");
    }

    fn write_class_start(&self, printer: &mut Printer) {
        let options = self.context.pool[self.id].settings.options.as_ref();
        write_doc_comment(self.context, printer, Element::Message(self.id));
        if options.is_some_and(|options| options.deprecated == Some(true)) {
            printer.print(&[], OBSOLETE_ATTRIBUTE);
        }
        if self.context.options.serializable {
            printer.print(&[], "[global::System.SerializableAttribute]\n");
        }
        let interface = match self.has_extension_ranges {
            true => "IExtendableMessage",
            false => "IMessage",
        };
        printer.print(
            &[("interface", interface)],
            r#"[global::System.Diagnostics.DebuggerDisplayAttribute("{ToString(),nq}")]
$access_level$ sealed partial class $class_name$ : pb::$interface$<$class_name$>
#if !GOOGLE_PROTOBUF_REFSTRUCT_COMPATIBILITY_MODE
    , pb::IBufferMessage
#endif
{
"#,
        );
    }

    fn write_static_members(&self, printer: &mut Printer) {
        printer.print(
            &[],
            r#"private static readonly pb::MessageParser<$class_name$> _parser = new pb::MessageParser<$class_name$>(() => new $class_name$());
private pb::UnknownFieldSet$nrt_annotation$ _unknownFields;
"#,
        );
        if self.has_extension_ranges {
            let file = &self.context.pool[self.context.file].name;
            // The runtime reads custom options from the descriptor types.
            let access = match DESCRIPTOR_FILES.contains(&file.as_str()) {
                true => "internal",
                false => "private",
            };
            printer.print(
                &[("access", access)],
                r#"$access$ pb::ExtensionSet<$class_name$>$nrt_annotation$ _extensions;
private pb::ExtensionSet<$class_name$>$nrt_annotation$  _Extensions { get { return _extensions; } }
"#,
            );
        }
        for i in self.presence_words() {
            printer.print(&[("i", &i.to_string())], "private int _hasBits$i$;\n");
        }
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            "public static pb::MessageParser<$class_name$> Parser { get { return _parser; } }\n\n",
        );
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            r#"public static pbr::MessageDescriptor Descriptor {
  get { return $descriptor_accessor$; }
}

"#,
        );
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            r#"pbr::MessageDescriptor pb::IMessage.Descriptor {
  get { return Descriptor; }
}

"#,
        );
        printer.print(&[], CODE_ATTRIBUTES);
    }

    fn write_fields(&self, printer: &mut Printer) {
        for field in &self.fields {
            write_field(printer, field, |field, printer| {
                printer.print(
                    &[],
                    r#"/// <summary>Field number for the "$descriptor_name$" field.</summary>
public const int $property_name$FieldNumber = $number$;
"#,
                );
                field.write_members(printer);
            });
            printer.print(&[], "\n");
        }
    }

    fn write_oneof(&self, printer: &mut Printer, oneof: OneofId) {
        let pool = self.context.pool;
        printer.push_variables(self.oneof_variables(oneof));
        printer.print(
            &[],
            r#"private object $name$_;
/// <summary>Enum of possible cases for the "$original_name$" oneof.</summary>
public enum $property_name$OneofCase {
  None = 0,
"#,
        );
        for field in &pool[oneof].fields {
            let case = oneof_case_name(pool, *field);
            let number = pool[*field].number.to_string();
            printer.print(
                &[("case", &case), ("number", &number)],
                "  $case$ = $number$,\n",
            );
        }
        printer.print(
            &[],
            r#"}
private $property_name$OneofCase $name$Case_ = $property_name$OneofCase.None;
"#,
        );
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            r#"public $property_name$OneofCase $property_name$Case {
  get { return $name$Case_; }
}

"#,
        );
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            r#"public void Clear$property_name$() {
  $name$Case_ = $property_name$OneofCase.None;
  $name$_ = null;
}

"#,
        );
        printer.pop_variables();
    }

    /// Writes code that copies fields from `other`: first those that are in
    /// no oneof, then the one that is set in each oneof.
    fn write_copies(&self, printer: &mut Printer, write: WriteField<'a>) {
        for field in &self.fields {
            if field.info().oneof.is_none() {
                write_field(printer, field, write);
            }
        }
        for oneof in &self.oneofs {
            printer.push_variables(self.oneof_variables(*oneof));
            printer.print(&[], "switch (other.$property_name$Case) {\n");
            printer.indent();
            let fields = self.fields.iter();
            for field in fields.filter(|f| f.info().oneof == Some(*oneof)) {
                let case = oneof_case_name(self.context.pool, field.info().id);
                printer.print(
                    &[("case", &case)],
                    "case $property_name$OneofCase.$case$:\n",
                );
                printer.indent();
                write_field(printer, field, write);
                printer.print(&[], "break;\n");
                printer.outdent();
            }
            printer.outdent();
            printer.print(&[], "}\n\n");
            printer.pop_variables();
        }
    }

    fn write_cloning(&self, printer: &mut Printer) {
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(&[], "public $class_name$($class_name$ other) : this() {\n");
        printer.indent();
        for i in self.presence_words() {
            printer.print(
                &[("i", &i.to_string())],
                "_hasBits$i$ = other._hasBits$i$;\n",
            );
        }
        self.write_copies(printer, |field, printer| field.write_cloning(printer));
        printer.print(
            &[],
            "_unknownFields = pb::UnknownFieldSet.Clone(other._unknownFields);\n",
        );
        if self.has_extension_ranges {
            printer.print(
                &[],
                "_extensions = pb::ExtensionSet.Clone(other._extensions);\n",
            );
        }
        printer.outdent();
        printer.print(&[], "}\n\n");
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            r#"public $class_name$ Clone() {
  return new $class_name$(this);
}

"#,
        );
    }

    fn write_equality(&self, printer: &mut Printer) {
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            r#"public override bool Equals(object$nrt_annotation$ other) {
  return Equals(other as $class_name$);
}

"#,
        );
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            r#"public bool Equals($class_name$$nrt_annotation$ other) {
  if (ReferenceEquals(other, null)) {
    return false;
  }
  if (ReferenceEquals(other, this)) {
    return true;
  }
"#,
        );
        printer.indent();
        for field in &self.fields {
            write_field(printer, field, |field, printer| field.write_equals(printer));
        }
        for oneof in &self.oneofs {
            printer.with_variables(self.oneof_variables(*oneof), |printer| {
                printer.print(
                    &[],
                    "if ($property_name$Case != other.$property_name$Case) return false;\n",
                );
            });
        }
        if self.has_extension_ranges {
            printer.print(
                &[],
                r#"if (!Equals(_extensions, other._extensions)) {
  return false;
}
"#,
            );
        }
        printer.outdent();
        printer.print(
            &[],
            "  return Equals(_unknownFields, other._unknownFields);\n}\n\n",
        );
        printer.print(&[], CODE_ATTRIBUTES);
        // Not zero, to tell empty messages from null.
        printer.print(
            &[],
            "public override int GetHashCode() {\n  int hash = 1;\n",
        );
        printer.indent();
        for field in &self.fields {
            write_field(printer, field, |field, printer| field.write_hash(printer));
        }
        for oneof in &self.oneofs {
            printer.with_variables(self.oneof_variables(*oneof), |printer| {
                printer.print(&[], "hash ^= (int) $name$Case_;\n");
            });
        }
        if self.has_extension_ranges {
            printer.print(
                &[],
                r#"if (_extensions != null) {
  hash ^= _extensions.GetHashCode();
}
"#,
            );
        }
        printer.print(
            &[],
            r#"if (_unknownFields != null) {
  hash ^= _unknownFields.GetHashCode();
}
return hash;
"#,
        );
        printer.outdent();
        printer.print(&[], "}\n\n");
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            r#"public override string ToString() {
  return pb::JsonFormatter.ToDiagnosticString(this);
}

"#,
        );
    }

    fn write_serialization(&self, printer: &mut Printer) {
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            r#"public void WriteTo(pb::CodedOutputStream output) {
#if !GOOGLE_PROTOBUF_REFSTRUCT_COMPATIBILITY_MODE
  output.WriteRawMessage(this);
#else
"#,
        );
        printer.with_indent(|printer| self.write_serialization_body(printer, "output"));
        printer.print(
            &[],
            r#"#endif
}

#if !GOOGLE_PROTOBUF_REFSTRUCT_COMPATIBILITY_MODE
"#,
        );
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            "void pb::IBufferMessage.InternalWriteTo(ref pb::WriteContext output) {\n",
        );
        printer.with_indent(|printer| self.write_serialization_body(printer, "ref output"));
        printer.print(&[], "}\n#endif\n\n");

        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(&[], "public int CalculateSize() {\n  int size = 0;\n");
        printer.indent();
        for field in &self.fields {
            write_field(printer, field, |field, printer| field.write_size(printer));
        }
        if self.has_extension_ranges {
            printer.print(
                &[],
                r#"if (_extensions != null) {
  size += _extensions.CalculateSize();
}
"#,
            );
        }
        printer.print(
            &[],
            r#"if (_unknownFields != null) {
  size += _unknownFields.CalculateSize();
}
return size;
"#,
        );
        printer.outdent();
        printer.print(&[], "}\n\n");
    }

    fn write_serialization_body(&self, printer: &mut Printer, output: &str) {
        printer.push_variables(vec![sub("maybe_ref_output", output)]);
        for field in self.fields_by_number() {
            write_field(printer, field, |field, printer| {
                field.write_serialization(printer);
            });
        }
        if self.has_extension_ranges {
            printer.print(
                &[],
                r#"if (_extensions != null) {
  _extensions.WriteTo($maybe_ref_output$);
}
"#,
            );
        }
        printer.print(
            &[],
            r#"if (_unknownFields != null) {
  _unknownFields.WriteTo($maybe_ref_output$);
}
"#,
        );
        printer.pop_variables();
    }

    fn write_merging(&self, printer: &mut Printer) {
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            r#"public void MergeFrom($class_name$ other) {
  if (other == null) {
    return;
  }
"#,
        );
        printer.indent();
        self.write_copies(printer, |field, printer| field.write_merging(printer));
        if self.has_extension_ranges {
            printer.print(
                &[],
                "pb::ExtensionSet.MergeFrom(ref _extensions, other._extensions);\n",
            );
        }
        printer.print(
            &[],
            "_unknownFields = pb::UnknownFieldSet.MergeFrom(_unknownFields, other._unknownFields);\n",
        );
        printer.outdent();
        printer.print(&[], "}\n\n");

        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            r#"public void MergeFrom(pb::CodedInputStream input) {
#if !GOOGLE_PROTOBUF_REFSTRUCT_COMPATIBILITY_MODE
  input.ReadRawMessage(this);
#else
"#,
        );
        printer.with_indent(|printer| self.write_parse_loop(printer, "input"));
        printer.print(
            &[],
            r#"#endif
}

#if !GOOGLE_PROTOBUF_REFSTRUCT_COMPATIBILITY_MODE
"#,
        );
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(
            &[],
            "void pb::IBufferMessage.InternalMergeFrom(ref pb::ParseContext input) {\n",
        );
        printer.with_indent(|printer| self.write_parse_loop(printer, "ref input"));
        printer.print(&[], "}\n#endif\n\n");
    }

    fn write_parse_loop(&self, printer: &mut Printer, input: &str) {
        printer.push_variables(vec![sub("maybe_ref_input", input)]);
        printer.print(
            &[],
            r#"uint tag;
while ((tag = input.ReadTag()) != 0) {
if ((tag & 7) == 4) {
  // Abort on any end group tag.
  return;
}
switch(tag) {
"#,
        );
        printer.indent();
        printer.indent();
        printer.print(
            &[],
            match self.has_extension_ranges {
                true => {
                    r#"default:
  if (!pb::ExtensionSet.TryMergeFieldFrom(ref _extensions, $maybe_ref_input$)) {
    _unknownFields = pb::UnknownFieldSet.MergeFieldFrom(_unknownFields, $maybe_ref_input$);
  }
  break;
"#
                }
                false => {
                    r#"default:
  _unknownFields = pb::UnknownFieldSet.MergeFieldFrom(_unknownFields, $maybe_ref_input$);
  break;
"#
                }
            },
        );
        for field in self.fields_by_number() {
            write_field(printer, field, |field, printer| {
                let node = field.info().field;
                // Packable fields are read with both encodings.
                if node.is_packable() {
                    let tag = make_tag(node.number, WireType::LengthDelimited);
                    printer.print(&[("tag", &tag.to_string())], "case $tag$:\n");
                }
                let tag = make_tag(node.number, node.kind().wire_type());
                printer.print(&[("tag", &tag.to_string())], "case $tag$: {\n");
                printer.indent();
                field.write_parsing(printer);
                printer.print(&[], "break;\n");
                printer.outdent();
                printer.print(&[], "}\n");
            });
        }
        printer.outdent();
        printer.print(&[], "}\n");
        printer.outdent();
        printer.print(&[], "}\n");
        printer.pop_variables();
    }

    fn write_nested_types(&self, printer: &mut Printer) {
        let pool = self.context.pool;
        let node = &pool[self.id];
        let messages = node.nested.iter().copied();
        let messages: Vec<MessageId> = messages.filter(|id| !pool.is_map_entry(*id)).collect();
        if node.enums.is_empty() && messages.is_empty() {
            return;
        }
        printer.print(
            &[],
            r#"#region Nested types
/// <summary>Container for nested types declared in the $class_name$ message type.</summary>
"#,
        );
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(&[], "public static partial class Types {\n");
        printer.indent();
        for id in &node.enums {
            write_enum(self.context, printer, *id);
        }
        for id in messages {
            write_message(self.context, printer, id);
        }
        printer.outdent();
        printer.print(&[], "}\n#endregion\n\n");
    }

    fn write_extensions(&self, printer: &mut Printer) {
        let extensions = &self.context.pool[self.id].extensions;
        if extensions.is_empty() {
            return;
        }
        printer.print(
            &[],
            r#"#region Extensions
/// <summary>Container for extensions for other messages declared in the $class_name$ message type.</summary>
"#,
        );
        printer.print(&[], CODE_ATTRIBUTES);
        printer.print(&[], "public static partial class Extensions {\n");
        printer.indent();
        for id in extensions {
            write_extension(self.context, printer, *id);
        }
        printer.outdent();
        printer.print(&[], "}\n#endregion\n\n");
    }
}
