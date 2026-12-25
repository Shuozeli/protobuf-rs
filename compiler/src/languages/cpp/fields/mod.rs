//! The parts of a message class that depend on the type of a field.

mod cord;
mod enumeration;
mod map;
mod message;
mod primitive;
mod string;

use crate::analyzer::pool::{self, Element, FieldId, MessageId, ValueKind};
use crate::generator::{call, sub, Printer, Sub};
use crate::schema::{AnnotationSemantic, FieldType};

use crate::languages::cpp::context::Context;
use crate::languages::cpp::field_traits::{declared_type, varint_size, StringType};
use crate::languages::cpp::names::camel_case;
use crate::languages::cpp::variable::{self, variable, Variable};

/// The field that the code is for.
#[derive(Clone, Copy)]
struct Base<'c> {
    context: &'c Context<'c>,
    id: FieldId,
}

impl<'c> Base<'c> {
    fn node(&self) -> &'c pool::Field {
        &self.context.pool[self.id]
    }

    fn is_oneof(&self) -> bool {
        self.context.real_oneof(self.id).is_some()
    }

    fn member(&self) -> String {
        self.context.field_member(self.id)
    }

    fn name(&self) -> String {
        self.context.field_name(self.id)
    }

    /// The message that the field belongs to.
    fn parent(&self) -> MessageId {
        let parent = self.node().containing_type;
        parent.unwrap_or_else(|| unreachable!("every field is in a message"))
    }

    fn release_name(&self) -> String {
        self.context
            .safe_function_name(self.parent(), self.id, "release_")
    }

    fn annotated_names(
        &self,
        prefixes: &[&str],
        semantic: Option<AnnotationSemantic>,
    ) -> Vec<Sub<'static>> {
        let name = self.name();
        let annotated = |prefix: &&str| {
            let annotation = self.context.annotation(Element::Field(self.id), semantic);
            sub(format!("{prefix}name"), format!("{prefix}{name}")).annotated_as(annotation)
        };
        prefixes.iter().map(annotated).collect()
    }

    /// Runs a function with variables such as `set_name` for the names of the
    /// accessors.
    fn with_accessor_names(&self, p: &mut Printer, write: impl FnOnce(&mut Printer)) {
        let prefixes = [
            "",
            "set_allocated_",
            "unsafe_arena_set_allocated_",
            "unsafe_arena_release_",
        ];
        let mut names = self.annotated_names(&prefixes, None);
        names.extend(self.annotated_names(&["set_", "add_"], Some(AnnotationSemantic::Set)));
        names.extend(self.annotated_names(&["mutable_"], Some(AnnotationSemantic::Alias)));
        let annotation = self.context.annotation(Element::Field(self.id), None);
        names.push(sub("release_name", self.release_name()).annotated_as(annotation));
        p.with_variables(names, write);
    }

    /// As [`Self::with_accessor_names`], for private accessors.
    fn with_private_accessor_names(&self, p: &mut Printer, write: impl FnOnce(&mut Printer)) {
        let prefixes = ["_internal_", "_internal_set_", "_internal_mutable_"];
        p.with_variables(self.annotated_names(&prefixes, None), write);
    }

    fn default_value(&self) -> Variable {
        variable("kDefault", self.context.default_value(self.id))
    }
}

/// Where a member is in its message, for members that look for their arena
/// from there.
fn metadata_offset() -> Sub<'static> {
    let write = |p: &mut Printer| {
        p.emit(
            vec![],
            r#"
            ::_pbi::InternalMetadataOffset::Build<
                $classtype$,
                PROTOBUF_FIELD_OFFSET($classtype$, _impl_.$name$_)>()
            "#,
        );
    };
    call("internal_metadata_offset", write).with_suffix("")
}

/// Code for one type of field.
trait FieldCode {
    fn base(&self) -> Base<'_>;

    fn variables(&self) -> Vec<Variable> {
        Vec::new()
    }

    fn private_members(&self, p: &mut Printer);
    fn secondary_private_members(&self, _p: &mut Printer) {}
    fn static_members(&self, _p: &mut Printer) {}
    fn accessor_declarations(&self, p: &mut Printer);
    fn private_accessor_declarations(&self, p: &mut Printer);
    fn inline_accessors(&self, p: &mut Printer);
    fn non_inline_accessors(&self, _p: &mut Printer) {}

    fn clear(&self, p: &mut Printer);
    /// Clears the field of `this_`, in `Clear()`.
    fn clear_message(&self, p: &mut Printer) {
        self.clear(p);
    }
    fn merge(&self, p: &mut Printer);
    fn swap(&self, p: &mut Printer);
    fn copy_construct(&self, _p: &mut Printer) {}
    fn destroy(&self, _p: &mut Printer) {}

    /// Whether the field has to be destroyed with its arena.
    fn needs_arena_destructor(&self) -> bool {
        false
    }
    fn destroy_on_arena(&self, _p: &mut Printer) {}

    fn constexpr_initializer(&self, p: &mut Printer) {
        self.member_initializer(p);
    }

    fn member_initializer(&self, p: &mut Printer) {
        let base = self.base();
        if base.node().is_repeated() {
            p.emit(
                vec![metadata_offset()],
                r#"
                $name$_ { visibility, $internal_metadata_offset$ }
                "#,
            );
        } else {
            p.with_variables(
                variable::to_subs(&[variable("default", base.context.default_value(base.id))]),
                |p| p.emit(vec![], "$name$_{$default$}"),
            );
        }
    }

    fn copy_initializer(&self, p: &mut Printer) {
        if self.base().node().is_repeated() {
            p.emit(
                vec![metadata_offset()],
                r#"
                $name$_ {
                  visibility, $internal_metadata_offset$, arena, from.$name$_
                }
                "#,
            );
        } else {
            p.emit(vec![], "$name$_{from.$name$_}");
        }
    }

    fn oneof_copy(&self, p: &mut Printer) {
        p.emit(vec![], "$field_$ = $from_field$;\n");
    }

    fn serialize(&self, p: &mut Printer);
    fn byte_size(&self, p: &mut Printer);

    fn is_initialized(&self, _p: &mut Printer) {}
    fn needs_is_initialized(&self) -> bool {
        false
    }

    fn merge_requires_arena(&self) -> bool {
        false
    }
}

/// Writes the parts of a message class for one field.
pub struct Field<'c> {
    base: Base<'c>,
    code: Box<dyn FieldCode + 'c>,
    variables: Vec<Variable>,
}

fn field_code<'c>(base: Base<'c>) -> Box<dyn FieldCode + 'c> {
    let node = base.node();
    if base.context.pool.is_map(base.id) {
        return Box::new(map::Map::new(base));
    }
    let string_type = base.context.string_type(base.id);
    match (node.value_kind(), node.is_repeated()) {
        (ValueKind::Message, true) => Box::new(message::Repeated::new(base)),
        (ValueKind::Message, false) if base.is_oneof() => Box::new(message::Oneof::new(base)),
        (ValueKind::Message, false) => Box::new(message::Singular::new(base)),
        (ValueKind::String, true) => Box::new(string::Repeated::new(base)),
        (ValueKind::String, false) if string_type == Some(StringType::Cord) => {
            if base.is_oneof() {
                Box::new(cord::Oneof::new(base))
            } else {
                Box::new(cord::Singular::new(base))
            }
        }
        (ValueKind::String, false) => Box::new(string::Singular::new(base)),
        (ValueKind::Enum, true) => Box::new(enumeration::Repeated::new(base)),
        (ValueKind::Enum, false) => Box::new(enumeration::Singular::new(base)),
        (_, true) => Box::new(primitive::Repeated::new(base)),
        (_, false) => Box::new(primitive::Singular::new(base)),
    }
}

/// Size of the tags around a value.
pub fn tag_size(number: i32, field_type: FieldType) -> usize {
    let size = varint_size((number as u32) << 3);
    if field_type == FieldType::Group {
        2 * size
    } else {
        size
    }
}

fn field_variables(base: &Base) -> Vec<Variable> {
    let context = base.context;
    let node = base.node();
    let name = base.name();
    let member = base.member();
    let is_strict = context.is_strict_utf8_string(base.id);
    let deprecated = if context.is_deprecated(base.id) {
        "[[deprecated]] "
    } else {
        ""
    };
    let mut variables = vec![
        variable("number", node.number),
        variable("pkg.Msg.field", &node.full_name),
        variable("this_field", format!("this_.{member}")),
        variable("this_mutable_field", format!("this_.{member}")),
        variable("from_field", format!("from.{member}")),
        variable("field_", member),
        variable("DeclaredType", declared_type(node.kind())),
        variable("Oneof", if base.is_oneof() { "Oneof" } else { "" }),
        variable("Utf8", if is_strict { "Utf8" } else { "Raw" }),
        variable("StrType", if is_strict { "String" } else { "Bytes" }),
        variable("kTagBytes", tag_size(node.number, node.kind())),
        variable("DEPRECATED", deprecated).with_suffix(" "),
        variable("name", name),
    ];
    if let Some(oneof) = node.containing_oneof {
        let oneof = &context.pool[oneof];
        let case = format!("{}_case()", oneof.name);
        let field_name = camel_case(&node.name, true);
        variables.push(variable("has_field", format!("{case} == k{field_name}")));
        variables.push(variable(
            "not_has_field",
            format!("{case} != k{field_name}"),
        ));
        variables.push(variable("oneof_name", &oneof.name));
        variables.push(variable("field_name", field_name));
    }
    variables
}

fn hasbit_variables(base: &Base, hasbit: Option<usize>) -> Vec<Variable> {
    let Some(index) = hasbit else {
        return vec![
            variable("set_hasbit", "").with_suffix(";"),
            variable("clear_hasbit", "").with_suffix(";"),
        ];
    };
    let bits = if base.context.pool.is_map_entry(base.parent()) {
        "_has_bits_"
    } else {
        "_impl_._has_bits_"
    };
    let word = format!("{bits}[{}]", index / 32);
    let mask = format!("0x{:08x}U", 1u32 << (index % 32));
    let arguments = format!("({word}, {mask})");
    vec![
        variable("has_hasbit", format!("CheckHasBit{arguments}")),
        variable("set_hasbit", format!("SetHasBit{arguments};")).with_suffix(";"),
        variable("clear_hasbit", format!("ClearHasBit{arguments};")).with_suffix(";"),
        variable("has_bits_array", word),
        variable("has_mask", mask),
    ]
}

impl<'c> Field<'c> {
    pub fn new(context: &'c Context<'c>, id: FieldId, hasbit: Option<usize>) -> Self {
        let base = Base { context, id };
        let code = field_code(base);
        let mut variables = field_variables(&base);
        variables.extend(hasbit_variables(&base, hasbit));
        variables.extend(context.field_tracker_calls(id));
        for own in code.variables() {
            variables.retain(|other| other.key() != own.key());
            variables.push(own);
        }
        Self {
            base,
            code,
            variables,
        }
    }

    /// The variables that templates for the field can use.
    pub fn variables(&self) -> &[Variable] {
        &self.variables
    }

    fn write(&self, p: &mut Printer, write: impl FnOnce(&dyn FieldCode, &mut Printer)) {
        variable::with(p, &self.variables, |p| write(self.code.as_ref(), p));
    }

    pub fn private_members(&self, p: &mut Printer) {
        self.write(p, |code, p| code.private_members(p));
    }

    pub fn secondary_private_members(&self, p: &mut Printer) {
        self.write(p, |code, p| code.secondary_private_members(p));
    }

    pub fn static_members(&self, p: &mut Printer) {
        self.write(p, |code, p| code.static_members(p));
    }

    pub fn accessor_declarations(&self, p: &mut Printer) {
        self.write(p, |code, p| {
            self.base
                .with_accessor_names(p, |p| code.accessor_declarations(p));
        });
    }

    pub fn private_accessor_declarations(&self, p: &mut Printer) {
        self.write(p, |code, p| {
            self.base
                .with_private_accessor_names(p, |p| code.private_accessor_declarations(p));
        });
    }

    pub fn inline_accessors(&self, p: &mut Printer) {
        self.write(p, |code, p| code.inline_accessors(p));
    }

    pub fn non_inline_accessors(&self, p: &mut Printer) {
        self.write(p, |code, p| code.non_inline_accessors(p));
    }

    pub fn clear(&self, p: &mut Printer) {
        self.write(p, |code, p| code.clear(p));
    }

    pub fn clear_message(&self, p: &mut Printer) {
        self.write(p, |code, p| code.clear_message(p));
    }

    pub fn merge(&self, p: &mut Printer) {
        self.write(p, |code, p| code.merge(p));
    }

    pub fn swap(&self, p: &mut Printer) {
        self.write(p, |code, p| code.swap(p));
    }

    pub fn copy_construct(&self, p: &mut Printer) {
        self.write(p, |code, p| code.copy_construct(p));
    }

    pub fn destroy(&self, p: &mut Printer) {
        self.write(p, |code, p| code.destroy(p));
    }

    pub fn needs_arena_destructor(&self) -> bool {
        self.code.needs_arena_destructor()
    }

    pub fn destroy_on_arena(&self, p: &mut Printer) {
        self.write(p, |code, p| code.destroy_on_arena(p));
    }

    pub fn constexpr_initializer(&self, p: &mut Printer) {
        self.write(p, |code, p| code.constexpr_initializer(p));
    }

    pub fn member_initializer(&self, p: &mut Printer) {
        self.write(p, |code, p| code.member_initializer(p));
    }

    pub fn copy_initializer(&self, p: &mut Printer) {
        self.write(p, |code, p| code.copy_initializer(p));
    }

    pub fn oneof_copy(&self, p: &mut Printer) {
        self.write(p, |code, p| code.oneof_copy(p));
    }

    pub fn serialize(&self, p: &mut Printer) {
        self.write(p, |code, p| code.serialize(p));
    }

    pub fn byte_size(&self, p: &mut Printer) {
        self.write(p, |code, p| code.byte_size(p));
    }

    pub fn is_initialized(&self, p: &mut Printer) {
        self.write(p, |code, p| code.is_initialized(p));
    }

    pub fn needs_is_initialized(&self) -> bool {
        self.code.needs_is_initialized()
    }

    pub fn merge_requires_arena(&self) -> bool {
        self.code.merge_requires_arena()
    }

    /// Whether copying the memory of the member copies the field.
    pub fn has_trivial_copy(&self) -> bool {
        self.base.context.is_numeric(self.base.id) && !self.base.node().is_repeated()
    }

    /// Whether the member needs no constructor.
    pub fn has_trivial_value(&self) -> bool {
        let node = self.base.node();
        !node.is_repeated() && node.value_kind() != ValueKind::String
    }

    pub fn has_trivial_zero_default(&self) -> bool {
        self.base.context.can_initialize_by_zeroing(self.base.id)
    }
}
