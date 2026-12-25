//! Source positions collected while parsing.

use crate::schema::SourceLocation;
use std::collections::HashMap;

use crate::parser::tokenizer::Token;

/// Which part of an element a message refers to.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum ErrorLocation {
    Name,
    Number,
    Type,
    Extendee,
    DefaultValue,
    InputType,
    OutputType,
    OptionName,
    OptionValue,
    Import,
    Editions,
    Symbol,
    Other,
}

/// Positions of descriptor elements for messages found after parsing.
///
/// Elements are addressed by their path in `FileDescriptorProto`, the same
/// field-number path `SourceCodeInfo` uses. Lines and columns start at 0.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SourceLocationTable {
    elements: HashMap<(Vec<i32>, ErrorLocation), (i32, i32)>,
    imports: HashMap<String, (i32, i32)>,
}

impl SourceLocationTable {
    pub fn find(&self, path: &[i32], location: ErrorLocation) -> Option<(i32, i32)> {
        self.elements.get(&(path.to_vec(), location)).copied()
    }

    /// All positions of elements, in no order.
    pub fn elements(&self) -> impl Iterator<Item = (&[i32], ErrorLocation, (i32, i32))> {
        let elements = self.elements.iter();
        elements.map(|((path, location), position)| (path.as_slice(), *location, *position))
    }

    /// All positions of imports, in no order.
    pub fn imports(&self) -> impl Iterator<Item = (&str, (i32, i32))> {
        let imports = self.imports.iter();
        imports.map(|(name, position)| (name.as_str(), *position))
    }

    pub fn find_import(&self, name: &str) -> Option<(i32, i32)> {
        self.imports.get(name).copied()
    }
}

/// An open or finished entry of [`LocationRecorder`].
#[derive(Debug, Clone, Copy)]
pub(crate) struct LocationId(usize);

/// Builds `SourceCodeInfo` entries in the order the elements start.
#[derive(Default)]
pub(crate) struct LocationRecorder {
    pub(crate) locations: Vec<SourceLocation>,
    pub(crate) table: SourceLocationTable,
}

impl LocationRecorder {
    /// Starts an entry at a token. Its path is the parent's plus `path`.
    pub(crate) fn open(
        &mut self,
        parent: Option<LocationId>,
        path: &[i32],
        token: &Token,
    ) -> LocationId {
        let mut full_path = match parent {
            Some(parent) => self.locations[parent.0].path.clone(),
            None => Vec::new(),
        };
        full_path.extend_from_slice(path);
        self.locations.push(SourceLocation {
            path: full_path,
            span: vec![token.line, token.column],
            ..Default::default()
        });
        LocationId(self.locations.len() - 1)
    }

    /// Ends an entry at the last consumed token, unless it was ended already.
    pub(crate) fn close(&mut self, id: LocationId, previous: &Token) {
        if self.locations[id.0].span.len() <= 2 {
            self.end_at(id, previous);
        }
    }

    pub(crate) fn add_path(&mut self, id: LocationId, component: i32) {
        self.locations[id.0].path.push(component);
    }

    pub(crate) fn entry_mut(&mut self, id: LocationId) -> &mut SourceLocation {
        &mut self.locations[id.0]
    }

    pub(crate) fn path(&self, id: LocationId) -> &[i32] {
        &self.locations[id.0].path
    }

    pub(crate) fn start_at(&mut self, id: LocationId, token: &Token) {
        let span = &mut self.locations[id.0].span;
        span[0] = token.line;
        span[1] = token.column;
    }

    pub(crate) fn start_at_location(&mut self, id: LocationId, other: LocationId) {
        let [line, column] = [0, 1].map(|i| self.locations[other.0].span[i]);
        let span = &mut self.locations[id.0].span;
        span[0] = line;
        span[1] = column;
    }

    pub(crate) fn end_at(&mut self, id: LocationId, token: &Token) {
        let span = &mut self.locations[id.0].span;
        if token.line != span[0] {
            span.push(token.line);
        }
        span.push(token.end_column);
    }

    /// Remembers where the entry starts, for messages about `element`.
    pub(crate) fn record(&mut self, id: LocationId, element: &[i32], location: ErrorLocation) {
        let span = &self.locations[id.0].span;
        self.table
            .elements
            .insert((element.to_vec(), location), (span[0], span[1]));
    }

    pub(crate) fn record_import(&mut self, id: LocationId, name: &str) {
        let span = &self.locations[id.0].span;
        self.table
            .imports
            .insert(name.to_string(), (span[0], span[1]));
    }
}
