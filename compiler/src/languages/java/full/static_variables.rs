//! The descriptors of messages. They are variables of the class for the file,
//! so that they are initialized in a fixed order.

use crate::analyzer::pool::{Element, MessageId};
use crate::generator::Printer;

use crate::languages::java::context::Context;
use crate::languages::java::names::static_identifier;
use crate::languages::java::template::Template;

/// Estimated size of the code to initialize a descriptor.
const DESCRIPTOR_SIZE: usize = 30;
/// Estimated size of the code to initialize an accessor table without fields.
const TABLE_SIZE: usize = 10;
/// Estimated size of the code for a field or oneof in the table.
const FIELD_SIZE: usize = 6;

/// Size of the initialization up to which the variables can be final. The
/// rest is initialized in other methods.
const MAX_STATIC_SIZE: usize = 1 << 15;

pub struct StaticVariables<'a> {
    context: &'a Context<'a>,
}

impl<'a> StaticVariables<'a> {
    pub fn new(context: &'a Context<'a>) -> Self {
        Self { context }
    }

    /// Declares the variables for all messages of the file.
    pub fn write_declarations(&self, p: &mut Printer) {
        let mut size = 0;
        for id in &self.context.pool[self.context.file].messages {
            self.write_declaration(*id, &mut size, p);
        }
    }

    fn write_declaration(&self, id: MessageId, size: &mut usize, p: &mut Printer) {
        let cx = self.context;
        let node = &cx.pool[id];
        let is_nested = cx
            .classes
            .is_nested_in_file_class(node.file, Element::Message(id));
        // Classes in other files need access.
        let visibility = if is_nested { "private " } else { "" };
        let final_if_small = |size: usize| {
            if size <= MAX_STATIC_SIZE {
                "final "
            } else {
                ""
            }
        };
        let identifier = static_identifier(&node.full_name);
        let descriptor_size = *size + DESCRIPTOR_SIZE;
        p.write_with(
            &[
                ("private", visibility),
                ("identifier", &identifier),
                ("final", final_if_small(*size)),
                ("final_table", final_if_small(descriptor_size)),
            ],
            r"
                $private$static $final$com.google.protobuf.Descriptors.Descriptor
                  internal_$identifier$_descriptor;
                $private$static $final_table$
                  com.google.protobuf.GeneratedMessage.FieldAccessorTable
                    internal_$identifier$_fieldAccessorTable;
            ",
        );
        let member_count = node.fields.len() + node.oneofs.len();
        *size = descriptor_size + TABLE_SIZE + FIELD_SIZE * member_count;
        for nested in &node.nested {
            self.write_declaration(*nested, size, p);
        }
    }

    /// Initializes the variables for a message and those in it. Returns the
    /// estimated size of the code.
    pub fn write_initialization(&self, id: MessageId, p: &mut Printer) -> usize {
        let cx = self.context;
        let node = &cx.pool[id];
        let index = node.path.last().copied().unwrap_or(0);
        let identifier = static_identifier(&node.full_name);
        let descriptor = match node.containing_type {
            Some(parent) => {
                let parent = static_identifier(&cx.pool[parent].full_name);
                format!("internal_{parent}_descriptor.getNestedType({index})")
            }
            None => format!("getDescriptor().getMessageType({index})"),
        };
        let oneofs = cx.real_oneofs(id);
        let fields = node.fields.iter();
        let fields = fields.map(|id| &cx.field_names(*id).capitalized_name);
        let names = oneofs
            .iter()
            .map(|id| &cx.oneof_names(*id).capitalized_name);
        let names = fields.chain(names).map(|name| format!("\"{name}\", "));
        p.write_with(
            &[
                ("identifier", &identifier),
                ("descriptor", &descriptor),
                ("names", &names.collect::<String>()),
            ],
            r"
                internal_$identifier$_descriptor =
                  $descriptor$;
                internal_$identifier$_fieldAccessorTable = new
                  com.google.protobuf.GeneratedMessage.FieldAccessorTable(
                    internal_$identifier$_descriptor,
                    new java.lang.String[] { $names$});
            ",
        );
        let member_count = node.fields.len() + oneofs.len();
        let mut size = DESCRIPTOR_SIZE + TABLE_SIZE + FIELD_SIZE * member_count;
        for nested in &node.nested {
            size += self.write_initialization(*nested, p);
        }
        size
    }
}
