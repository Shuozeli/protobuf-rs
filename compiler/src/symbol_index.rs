//! Finds the file of a descriptor set that declares a symbol.

use protoc_rs_schema::*;
use std::collections::{BTreeMap, HashSet};
use std::ops::Bound;

/// Top-level symbols of the files of one descriptor set.
///
/// Values of enums cannot be found, as in `protoc`.
#[derive(Debug, Default)]
pub(crate) struct SymbolIndex {
    /// Position of the file by symbol. No symbol is nested in another.
    files: BTreeMap<String, usize>,
    /// Fully qualified extended type and number.
    extensions: HashSet<(String, i32)>,
}

/// Whether `inner` is `outer` or nested in it.
fn contains(outer: &str, inner: &str) -> bool {
    let rest = inner.strip_prefix(outer);
    rest.is_some_and(|rest| rest.is_empty() || rest.starts_with('.'))
}

fn up_to(name: &str) -> (Bound<&str>, Bound<&str>) {
    (Bound::Unbounded, Bound::Included(name))
}

fn is_symbol_name(name: &str) -> bool {
    name.chars()
        .all(|c| c == '.' || c == '_' || c.is_ascii_alphanumeric())
}

fn text(value: &Option<String>) -> &str {
    value.as_deref().unwrap_or_default()
}

impl SymbolIndex {
    pub(crate) fn new(files: &[FileDescriptorProto]) -> Result<Self, String> {
        let mut index = Self::default();
        for (position, file) in files.iter().enumerate() {
            index.add_file(file, position)?;
        }
        Ok(index)
    }

    fn add_file(&mut self, file: &FileDescriptorProto, position: usize) -> Result<(), String> {
        let scope = match text(&file.package) {
            "" => String::new(),
            package => format!("{package}."),
        };
        for message in &file.message_type {
            self.add_symbol(format!("{scope}{}", text(&message.name)), position)?;
            self.add_nested_extensions(text(&file.name), message)?;
        }
        for item in &file.enum_type {
            self.add_symbol(format!("{scope}{}", text(&item.name)), position)?;
        }
        for extension in &file.extension {
            self.add_symbol(format!("{scope}{}", text(&extension.name)), position)?;
            self.add_extension(text(&file.name), extension)?;
        }
        for service in &file.service {
            self.add_symbol(format!("{scope}{}", text(&service.name)), position)?;
        }
        Ok(())
    }

    fn add_symbol(&mut self, name: String, position: usize) -> Result<(), String> {
        if !is_symbol_name(&name) {
            return Err(format!("Invalid symbol name: {name}"));
        }
        let after = (Bound::Excluded(name.as_str()), Bound::Unbounded);
        let previous = self.files.range::<str, _>(up_to(&name)).next_back();
        let next = self.files.range::<str, _>(after).next();
        let is_conflict = |other: &&String| contains(other, &name) || contains(&name, other);
        let neighbours = previous.into_iter().chain(next).map(|(other, _)| other);
        if let Some(other) = neighbours.into_iter().find(is_conflict) {
            return Err(format!(
                "Symbol name \"{name}\" conflicts with the existing symbol \"{other}\"."
            ));
        }
        self.files.insert(name, position);
        Ok(())
    }

    fn add_nested_extensions(
        &mut self,
        file: &str,
        message: &DescriptorProto,
    ) -> Result<(), String> {
        for nested in &message.nested_type {
            self.add_nested_extensions(file, nested)?;
        }
        for extension in &message.extension {
            self.add_extension(file, extension)?;
        }
        Ok(())
    }

    fn add_extension(&mut self, file: &str, field: &FieldDescriptorProto) -> Result<(), String> {
        let extendee = text(&field.extendee);
        let Some(full_name) = extendee.strip_prefix('.') else {
            return Ok(());
        };
        let number = field.number.unwrap_or(0);
        if !self.extensions.insert((full_name.to_string(), number)) {
            return Err(format!(
                "Extension conflicts with extension already in database: extend {extendee} {{ {} \
                 = {number} }} from:{file}",
                text(&field.name)
            ));
        }
        Ok(())
    }

    /// Position of the file that declares the symbol or a type around it.
    pub(crate) fn find(&self, full_name: &str) -> Option<usize> {
        let (name, position) = self.files.range::<str, _>(up_to(full_name)).next_back()?;
        contains(name, full_name).then_some(*position)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn file_with_messages(names: &[&str]) -> FileDescriptorProto {
        let messages = names.iter().map(|name| DescriptorProto {
            name: Some(name.to_string()),
            ..Default::default()
        });
        FileDescriptorProto {
            package: Some("a".to_string()),
            message_type: messages.collect(),
            ..Default::default()
        }
    }

    #[test]
    fn nested_symbols_belong_to_the_file_of_the_outer_type() {
        // Arrange
        let files = [file_with_messages(&["Foo"]), file_with_messages(&["Bar"])];
        let index = SymbolIndex::new(&files).unwrap();

        // Act
        let found = ["a.Bar.Inner", "a.Foo", "a.FooBar"].map(|name| index.find(name));

        // Assert
        assert_eq!(found, [Some(1), Some(0), None]);
    }

    #[test]
    fn duplicate_symbols_are_rejected() {
        // Arrange
        let files = [file_with_messages(&["Foo", "Foo"])];

        // Act
        let error = SymbolIndex::new(&files).unwrap_err();

        // Assert
        assert_eq!(
            error,
            "Symbol name \"a.Foo\" conflicts with the existing symbol \"a.Foo\"."
        );
    }
}
