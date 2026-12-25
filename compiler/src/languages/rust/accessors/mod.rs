//! Accessors of fields: the methods in Rust and, for the C++ kernel, the C++
//! functions they call.

mod default_value;
mod map;
mod presence;
mod repeated;
mod singular_cord;
mod singular_message;
mod singular_scalar;
mod singular_string;

use crate::analyzer::pool::{Field, FieldId, ValueKind};
use crate::generator::{sub, Printer, Sub};
use crate::languages::rust::context::Context;
use crate::languages::rust::cpp_names::{field_name, qualified_containing_message};
use crate::languages::rust::mini_descriptor::field_index;
use crate::languages::rust::names::{accessor_name, field_comment, safe_name, thunk_name};

/// The types of a message that have accessors.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Receiver {
    Owned,
    Mut,
    View,
}

impl Receiver {
    /// `self` of methods that do not change anything.
    pub fn view_self(self) -> &'static str {
        match self {
            Self::View => "self",
            Self::Owned | Self::Mut => "&self",
        }
    }

    pub fn view_lifetime(self) -> &'static str {
        match self {
            Self::View => "'msg",
            Self::Owned | Self::Mut => "'_",
        }
    }

    fn can_change(self) -> bool {
        self != Self::View
    }
}

/// What kind of accessors a field has.
enum Kind {
    Unsupported,
    Map,
    Repeated,
    Scalar,
    String,
    Cord,
    Message,
}

/// A field with what its templates need.
#[derive(Clone, Copy)]
struct Accessors<'a> {
    ctx: Context<'a>,
    id: FieldId,
    field: &'a Field,
}

/// Fields that the C++ code has no usable accessors for are not supported.
pub fn is_supported_field(ctx: Context, id: FieldId) -> bool {
    ctx.is_upb() || !ctx.string_types.has_private_accessors(ctx.pool, id)
}

/// Writes the methods of one of the types of the message.
pub fn generate_methods(ctx: Context, p: &mut Printer, id: FieldId, receiver: Receiver) {
    let accessors = Accessors::new(ctx, id);
    p.emit(
        vec![sub("comment", field_comment(ctx.pool, accessors.field))],
        "// $comment$\n",
    );
    p.push_variables(vec![
        sub("field", safe_name(&accessors.name())),
        sub("raw_field_name", accessors.name()),
        sub("Type", ctx.type_path(accessors.field)),
        sub("view_lifetime", receiver.view_lifetime()),
        sub("view_self", receiver.view_self()),
        sub("upb_mt_field_index", field_index(ctx.pool, id)),
    ]);
    if accessors.has_presence_accessors() {
        accessors.presence_methods(p, receiver);
    }
    match accessors.kind() {
        Kind::Unsupported => p.emit(
            vec![],
            r"
                // Unsupported field! :(

            ",
        ),
        Kind::Map => accessors.map_methods(p, receiver),
        Kind::Repeated => accessors.repeated_methods(p, receiver),
        Kind::Scalar => accessors.scalar_methods(p, receiver),
        Kind::String => accessors.string_methods(p, receiver),
        Kind::Cord => accessors.cord_methods(p, receiver),
        Kind::Message => accessors.message_methods(p, receiver),
    }
    p.pop_variables();
    p.print_raw("\n");
}

/// Declares the C++ functions.
pub fn generate_extern_c(ctx: Context, p: &mut Printer, id: FieldId) {
    let accessors = Accessors::new(ctx, id);
    p.push_variables(accessors.thunk_variables());
    p.push_variables(vec![sub("Type", ctx.type_path(accessors.field))]);
    if accessors.has_presence_accessors() {
        accessors.presence_extern_c(p);
    }
    match accessors.kind() {
        Kind::Unsupported => {}
        Kind::Map => accessors.map_extern_c(p),
        Kind::Repeated => accessors.repeated_extern_c(p),
        Kind::Scalar => accessors.scalar_extern_c(p),
        Kind::String => accessors.string_extern_c(p),
        Kind::Cord => accessors.cord_extern_c(p),
        Kind::Message => accessors.message_extern_c(p),
    }
    p.pop_variables();
    p.pop_variables();
    p.print_raw("\n");
}

/// Writes the C++ functions.
pub fn generate_thunks(ctx: Context, p: &mut Printer, id: FieldId) {
    let accessors = Accessors::new(ctx, id);
    let field = accessors.field;
    p.push_variables(accessors.thunk_variables());
    p.push_variables(vec![
        sub("field", field_name(ctx.pool, field)),
        sub(
            "QualifiedMsg",
            qualified_containing_message(ctx.pool, field),
        ),
    ]);
    if accessors.has_presence_accessors() {
        accessors.presence_thunks(p);
    }
    match accessors.kind() {
        Kind::Unsupported => {}
        Kind::Map => accessors.map_thunks(p),
        Kind::Repeated => accessors.repeated_thunks(p),
        Kind::Scalar => accessors.scalar_thunks(p),
        Kind::String => accessors.string_thunks(p),
        Kind::Cord => accessors.cord_thunks(p),
        Kind::Message => accessors.message_thunks(p),
    }
    p.pop_variables();
    p.pop_variables();
    p.print_raw("\n");
}

impl<'a> Accessors<'a> {
    fn new(ctx: Context<'a>, id: FieldId) -> Self {
        Self {
            ctx,
            id,
            field: &ctx.pool[id],
        }
    }

    fn kind(&self) -> Kind {
        if !is_supported_field(self.ctx, self.id) {
            return Kind::Unsupported;
        }
        if self.ctx.pool.is_map(self.id) {
            return Kind::Map;
        }
        if self.field.is_repeated() {
            return Kind::Repeated;
        }
        match self.field.value_kind() {
            ValueKind::Message => Kind::Message,
            ValueKind::String if self.is_cord() => Kind::Cord,
            ValueKind::String => Kind::String,
            _ => Kind::Scalar,
        }
    }

    fn is_cord(&self) -> bool {
        self.ctx.is_cpp() && self.ctx.string_types.is_cord(self.ctx.pool, self.id)
    }

    fn has_presence_accessors(&self) -> bool {
        self.field.has_presence() && is_supported_field(self.ctx, self.id)
    }

    /// Name of the field in methods.
    fn name(&self) -> String {
        accessor_name(self.ctx.pool, self.id)
    }

    /// Name of the method that returns the value.
    fn getter_name(&self) -> String {
        let name = safe_name(&self.name());
        self.ctx.annotated(&name, &self.field.path)
    }

    fn setter_name(&self) -> String {
        let name = format!("set_{}", self.name());
        self.ctx.annotated_setter(&name, &self.field.path)
    }

    fn thunk(&self, operation: &str) -> String {
        thunk_name(&self.field.full_name, operation)
    }

    /// Names of the C++ functions for the field.
    fn thunk_variables(&self) -> Vec<Sub<'static>> {
        let names = [
            ("getter_thunk", "get"),
            ("getter_mut_thunk", "get_mut"),
            ("setter_thunk", "set"),
            ("move_setter_thunk", "move_set"),
            ("hazzer_thunk", "has"),
            ("clearer_thunk", "clear"),
            ("is_flat_thunk", "cord_is_flat"),
            ("borrowed_getter_thunk", "get_cord_borrowed"),
            ("owned_getter_thunk", "get_cord_owned"),
        ];
        let names = names.into_iter();
        names
            .map(|(key, operation)| sub(key, self.thunk(operation)))
            .collect()
    }
}
