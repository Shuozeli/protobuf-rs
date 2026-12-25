//! Groups of messages that contain each other.

use std::collections::{BTreeSet, HashMap};

use crate::analyzer::pool::{DescriptorPool, FieldId, FileId, MessageId};

use crate::languages::cpp::context::Context;

/// Position in [`Components::components`].
pub type ComponentId = usize;

#[derive(Debug, Clone)]
struct Component {
    /// Sorted by full name.
    messages: Vec<MessageId>,
    children: BTreeSet<ComponentId>,
    contains_required: bool,
    contains_extension: bool,
}

/// The strongly connected components found so far.
#[derive(Debug, Default)]
pub struct Components {
    components: Vec<Component>,
    component_of: HashMap<MessageId, ComponentId>,
    /// Tarjan's algorithm: when each message was first seen.
    seen: HashMap<MessageId, usize>,
    stack: Vec<MessageId>,
}

fn field_messages(pool: &DescriptorPool, message: MessageId) -> Vec<MessageId> {
    let fields = pool[message].fields.iter();
    fields
        .filter_map(|field| pool[*field].message_type)
        .collect()
}

impl Components {
    /// Returns the lowest position on the stack that the message can reach.
    fn visit(&mut self, pool: &DescriptorPool, message: MessageId) -> usize {
        let index = self.seen.len();
        self.seen.insert(message, index);
        self.stack.push(message);
        let mut lowest = index;
        for child in field_messages(pool, message) {
            if self.component_of.contains_key(&child) {
                continue;
            }
            let reached = match self.seen.get(&child) {
                Some(seen) => *seen,
                None => self.visit(pool, child),
            };
            lowest = lowest.min(reached);
        }
        if lowest == index {
            self.close(pool, message);
        }
        lowest
    }

    /// Makes a component of everything on the stack down to a message.
    fn close(&mut self, pool: &DescriptorPool, root: MessageId) {
        let id = self.components.len();
        let start = self.stack.iter().rposition(|message| *message == root);
        let mut messages = self.stack.split_off(start.unwrap_or(0));
        for message in &messages {
            self.component_of.insert(*message, id);
        }
        messages.sort_by(|a, b| pool[*a].full_name.cmp(&pool[*b].full_name));

        let fields = messages.iter().flat_map(|message| &pool[*message].fields);
        let mut component = Component {
            children: BTreeSet::new(),
            contains_required: fields.clone().any(|field| pool[*field].is_required()),
            contains_extension: messages
                .iter()
                .any(|message| !pool[*message].extension_ranges.is_empty()),
            messages: Vec::new(),
        };
        let field_types = fields.filter_map(|field| pool[*field].message_type);
        for child in field_types.map(|message| self.component_of[&message]) {
            if child != id && component.children.insert(child) {
                let child = &self.components[child];
                component.contains_required |= child.contains_required;
                component.contains_extension |= child.contains_extension;
            }
        }
        component.messages = messages;
        self.components.push(component);
    }
}

impl Context<'_> {
    pub fn component_of(&self, message: MessageId) -> ComponentId {
        if let Some(id) = self.components.borrow().component_of.get(&message) {
            return *id;
        }
        let mut components = self.components.borrow_mut();
        components.visit(self.pool, message);
        components.component_of[&message]
    }

    fn component_property(&self, message: MessageId, get: fn(&Component) -> bool) -> bool {
        let id = self.component_of(message);
        get(&self.components.borrow().components[id])
    }

    /// Whether a message or one inside it has required fields.
    pub fn has_required_fields(&self, message: MessageId) -> bool {
        self.component_property(message, |c| c.contains_required || c.contains_extension)
    }

    pub fn is_weak(&self, field: FieldId) -> bool {
        let options = self.pool[field].settings.options.as_ref();
        options.is_some_and(|options| options.weak == Some(true))
    }

    /// The messages of a file, those that contain others first.
    pub fn sorted_messages(&self, file: FileId) -> Vec<MessageId> {
        let messages = self.messages_in_file(file);
        let in_file: BTreeSet<MessageId> = messages.iter().copied().collect();
        let mut pending: Vec<_> = messages.iter().map(|m| self.component_of(*m)).collect();
        let components = self.components.borrow();
        let components = &components.components;

        // For every reachable component, the components that contain it and
        // how many it contains itself.
        let mut parents: HashMap<ComponentId, Vec<ComponentId>> = HashMap::new();
        let mut open_children: HashMap<ComponentId, usize> = HashMap::new();
        while let Some(id) = pending.pop() {
            if open_children.contains_key(&id) {
                continue;
            }
            open_children.insert(id, components[id].children.len());
            for child in &components[id].children {
                parents.entry(*child).or_default().push(id);
                pending.push(*child);
            }
        }

        let mut sorted = Vec::new();
        let ready = open_children.iter().filter(|(_, count)| **count == 0);
        let mut next: Vec<ComponentId> = ready.map(|(id, _)| *id).collect();
        while !next.is_empty() {
            let mut current = std::mem::take(&mut next);
            current.sort_by(|a, b| {
                let name = |id: &ComponentId| &self.pool[components[*id].messages[0]].full_name;
                name(b).cmp(name(a))
            });
            for id in current {
                let own = components[id].messages.iter();
                sorted.extend(own.filter(|message| in_file.contains(message)));
                for parent in parents.get(&id).into_iter().flatten() {
                    if let Some(count) = open_children.get_mut(parent) {
                        *count -= 1;
                        if *count == 0 {
                            next.push(*parent);
                        }
                    }
                }
            }
        }
        sorted
    }
}
