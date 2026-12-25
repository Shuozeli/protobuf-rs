//! Name conversions and the naming style rules of editions 2024 and later.

/// `foo_bar` to `fooBar` or `FooBar`.
pub fn to_camel_case(input: &str, lower_first: bool) -> String {
    let mut result = to_json_name_from(input, !lower_first);
    if lower_first {
        if let Some(first) = result.get_mut(0..1) {
            first.make_ascii_lowercase();
        }
    }
    result
}

/// Default JSON name of a field.
pub fn to_json_name(input: &str) -> String {
    to_json_name_from(input, false)
}

fn to_json_name_from(input: &str, mut capitalize_next: bool) -> String {
    let mut result = String::with_capacity(input.len());
    for c in input.chars() {
        if c == '_' {
            capitalize_next = true;
        } else if capitalize_next {
            result.push(c.to_ascii_uppercase());
            capitalize_next = false;
        } else {
            result.push(c);
        }
    }
    result
}

/// `FOO_BAR` to `FooBar`.
pub fn enum_value_to_pascal_case(input: &str) -> String {
    let mut next_upper = true;
    let mut result = String::with_capacity(input.len());
    for c in input.chars() {
        if c == '_' {
            next_upper = true;
        } else {
            result.push(if next_upper {
                c.to_ascii_uppercase()
            } else {
                c.to_ascii_lowercase()
            });
            next_upper = false;
        }
    }
    result
}

/// Removes the name of an enum from the front of its value names, ignoring
/// case and underscores.
pub struct PrefixRemover {
    prefix: Vec<u8>,
}

impl PrefixRemover {
    pub fn new(prefix: &str) -> Self {
        Self {
            prefix: prefix
                .bytes()
                .filter(|b| *b != b'_')
                .map(|b| b.to_ascii_lowercase())
                .collect(),
        }
    }

    /// Returns the name unchanged when it does not start with the prefix or
    /// would become empty.
    pub fn remove<'a>(&self, name: &'a str) -> &'a str {
        let bytes = name.as_bytes();
        let mut matched = 0;
        let mut pos = 0;
        while pos < bytes.len() && matched < self.prefix.len() {
            if bytes[pos] != b'_' {
                if bytes[pos].to_ascii_lowercase() != self.prefix[matched] {
                    return name;
                }
                matched += 1;
            }
            pos += 1;
        }
        if matched < self.prefix.len() {
            return name;
        }
        while bytes.get(pos) == Some(&b'_') {
            pos += 1;
        }
        match name.get(pos..) {
            Some(rest) if !rest.is_empty() => rest,
            _ => name,
        }
    }
}

fn has_bad_underscores(name: &str) -> bool {
    let bytes = name.as_bytes();
    bytes.first() == Some(&b'_')
        || bytes.last() == Some(&b'_')
        || bytes
            .windows(2)
            .any(|pair| pair[0] == b'_' && !pair[1].is_ascii_alphabetic())
}

pub fn check_title_case(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("is empty");
    }
    if !name.bytes().all(|b| b.is_ascii_alphanumeric()) {
        return Err("should be TitleCase");
    }
    if !name.as_bytes()[0].is_ascii_uppercase() {
        return Err("should begin with a capital letter");
    }
    Ok(())
}

pub fn check_lower_snake_case(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("is empty");
    }
    let allowed = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'_' || b == b'.';
    if !name.bytes().all(allowed) {
        return Err("should be lower_snake_case");
    }
    if !name.as_bytes()[0].is_ascii_lowercase() {
        return Err("should begin with a lower case letter");
    }
    if has_bad_underscores(name) {
        return Err("contains style violating underscores");
    }
    Ok(())
}

pub fn check_upper_snake_case(name: &str) -> Result<(), &'static str> {
    if name.is_empty() {
        return Err("is empty");
    }
    let allowed = |b: u8| b.is_ascii_uppercase() || b.is_ascii_digit() || b == b'_';
    if !name.bytes().all(allowed) {
        return Err("should be UPPER_SNAKE_CASE");
    }
    if !name.as_bytes()[0].is_ascii_uppercase() {
        return Err("should begin with an upper case letter");
    }
    if has_bad_underscores(name) {
        return Err("contains style violating underscores");
    }
    Ok(())
}

/// Checks a field or oneof name against names its siblings generate.
/// `is_sibling` tells whether the message has a field or oneof of that name.
pub fn check_no_accessor_collision(
    name: &str,
    is_sibling: impl Fn(&str) -> bool,
) -> Result<(), String> {
    if name == "descriptor" {
        return Err(
            "should not be named descriptor. This can cause collisions in generated code.".into(),
        );
    }
    for prefix in ["has_", "get_", "set_", "clear_"] {
        if let Some(rest) = name.strip_prefix(prefix).filter(|rest| is_sibling(rest)) {
            return Err(format!(
                "should not begin with {prefix} if a field named {rest} exists. \
                 This can cause collisions in generated code."
            ));
        }
    }
    let suffix = "_value";
    if let Some(rest) = name.strip_suffix(suffix).filter(|rest| is_sibling(rest)) {
        return Err(format!(
            "should not end with {suffix} if a field named {rest} exists. \
             This can cause collisions in generated code."
        ));
    }
    Ok(())
}

pub fn is_valid_identifier(name: &str) -> bool {
    name.bytes().all(|b| b.is_ascii_alphanumeric() || b == b'_')
}

/// Accepts names such as `a.b.C`, with or without a leading dot.
pub fn is_valid_qualified_name(name: &str) -> bool {
    let mut last_was_dot = false;
    for b in name.bytes() {
        if b == b'.' {
            if last_was_dot {
                return false;
            }
            last_was_dot = true;
        } else if b.is_ascii_alphanumeric() || b == b'_' {
            last_was_dot = false;
        } else {
            return false;
        }
    }
    !name.is_empty() && !last_was_dot
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn json_name_drops_underscores_and_capitalizes() {
        // Arrange
        let names = ["foo_bar", "FooBar", "_foo", "foo__bar_1"];

        // Act
        let json: Vec<String> = names.iter().map(|n| to_json_name(n)).collect();

        // Assert
        assert_eq!(json, ["fooBar", "FooBar", "Foo", "fooBar1"]);
    }

    #[test]
    fn enum_prefix_is_removed_ignoring_case_and_underscores() {
        // Arrange
        let remover = PrefixRemover::new("FooBar");

        // Act
        let stripped =
            ["FOO_BAR_BAZ", "FOOBARBAZ", "FOO_BAR", "FOO_BAZ"].map(|n| remover.remove(n));

        // Assert
        assert_eq!(stripped, ["BAZ", "BAZ", "FOO_BAR", "FOO_BAZ"]);
    }

    #[test]
    fn snake_case_rejects_digits_after_underscore() {
        // Arrange
        let name = "field_1";

        // Act
        let result = check_lower_snake_case(name);

        // Assert
        assert_eq!(result, Err("contains style violating underscores"));
    }
}
