//! Collects the paths of required fields that are not set.

#[cfg(not(feature = "std"))]
use alloc::{format, string::String, vec::Vec};

/// Paths of required fields without a value, such as `items[2].name`.
#[derive(Debug, Default)]
pub struct MissingFields {
    parents: Vec<(&'static str, Option<usize>)>,
    paths: Vec<String>,
}

impl MissingFields {
    /// Adds a field of the current message.
    pub fn add(&mut self, name: &'static str) {
        let mut path = String::new();
        for (parent, index) in &self.parents {
            path.push_str(parent);
            if let Some(index) = index {
                path.push_str(&format!("[{index}]"));
            }
            path.push('.');
        }
        path.push_str(name);
        self.paths.push(path);
    }

    /// Checks messages inside of a field of the current message.
    pub fn inside<T>(
        &mut self,
        name: &'static str,
        messages: impl IntoIterator<Item = T>,
        check: impl Fn(T, &mut Self),
    ) {
        for message in messages {
            self.parents.push((name, None));
            check(message, self);
            self.parents.pop();
        }
    }

    /// Checks the messages of a repeated field or map of the current message.
    pub fn inside_repeated<T>(
        &mut self,
        name: &'static str,
        messages: impl IntoIterator<Item = T>,
        check: impl Fn(T, &mut Self),
    ) {
        for (index, message) in messages.into_iter().enumerate() {
            self.parents.push((name, Some(index)));
            check(message, self);
            self.parents.pop();
        }
    }

    /// The paths, in the order of the fields.
    pub fn into_paths(self) -> Vec<String> {
        self.paths
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn paths_name_the_parents() {
        // Arrange
        let mut missing = MissingFields::default();

        // Act
        missing.add("id");
        missing.inside("body", [()], |(), missing| missing.add("text"));
        missing.inside_repeated("items", [false, true], |has_name, missing| {
            if !has_name {
                missing.add("name");
            }
        });

        // Assert
        assert_eq!(missing.into_paths(), ["id", "body.text", "items[0].name"]);
    }
}
