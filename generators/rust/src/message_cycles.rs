//! Messages that refer to each other.

use protoc_rs_analyzer::pool::{DescriptorPool, FileId, MessageId};
use std::collections::HashMap;
use std::rc::Rc;

/// The strongly connected components of the messages of a file, found with
/// Tarjan's algorithm. Files cannot import each other in circles, so no
/// component has messages of several files.
#[derive(Default)]
pub struct MessageCycles {
    components: HashMap<MessageId, Rc<[MessageId]>>,
    /// Order in which messages without a component were found.
    indexes: HashMap<MessageId, usize>,
    stack: Vec<MessageId>,
}

impl MessageCycles {
    pub fn new(pool: &DescriptorPool, file: FileId) -> Self {
        let mut cycles = Self::default();
        for message in &pool[file].messages {
            cycles.add(pool, *message);
        }
        cycles
    }

    /// All messages that the message can reach and that can reach it,
    /// including itself, by name.
    pub fn component(&self, message: MessageId) -> &[MessageId] {
        &self.components[&message]
    }

    fn add(&mut self, pool: &DescriptorPool, message: MessageId) {
        if !self.components.contains_key(&message) {
            self.visit(pool, message);
        }
        for nested in &pool[message].nested {
            self.add(pool, *nested);
        }
    }

    /// Returns the lowest index of a message that this one can reach.
    fn visit(&mut self, pool: &DescriptorPool, message: MessageId) -> usize {
        let index = self.indexes.len();
        let position = self.stack.len();
        self.indexes.insert(message, index);
        self.stack.push(message);

        let mut lowest = index;
        let fields = pool[message].fields.iter();
        for next in fields.filter_map(|field| pool[*field].message_type) {
            if pool[next].file != pool[message].file || self.components.contains_key(&next) {
                continue;
            }
            let reached = match self.indexes.get(&next) {
                Some(index) => *index,
                None => self.visit(pool, next),
            };
            lowest = lowest.min(reached);
        }
        if lowest == index {
            let mut component = self.stack.split_off(position);
            component.sort_by(|a, b| pool[*a].full_name.cmp(&pool[*b].full_name));
            let component: Rc<[MessageId]> = component.into();
            for member in component.iter() {
                self.components.insert(*member, Rc::clone(&component));
            }
        }
        lowest
    }
}
