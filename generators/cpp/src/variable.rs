//! Template variables that are kept and used for more than one template.

use protoc_rs_generator::{sub, Printer, Sub};

#[derive(Debug, Clone)]
pub struct Variable {
    key: String,
    value: String,
    /// Characters after the variable that are left out.
    suffix: &'static str,
    /// Whether an empty text also leaves out the parentheses after it.
    is_function: bool,
}

pub fn variable(key: impl Into<String>, value: impl ToString) -> Variable {
    Variable {
        key: key.into(),
        value: value.to_string(),
        suffix: "",
        is_function: false,
    }
}

impl Variable {
    pub fn key(&self) -> &str {
        &self.key
    }

    pub fn with_suffix(mut self, suffix: &'static str) -> Self {
        self.suffix = suffix;
        self
    }

    /// Leaves out the parentheses after the variable if it is empty.
    pub fn conditional_function_call(mut self) -> Self {
        self.is_function = true;
        self
    }
}

pub fn to_subs(variables: &[Variable]) -> Vec<Sub<'static>> {
    let to_sub = |variable: &Variable| {
        let sub = sub(variable.key.clone(), &variable.value);
        if variable.is_function {
            sub.conditional_function_call()
        } else if variable.suffix.is_empty() {
            sub
        } else {
            sub.with_suffix(variable.suffix)
        }
    };
    variables.iter().map(to_sub).collect()
}

/// Runs a function with more variables.
pub fn with(p: &mut Printer, variables: &[Variable], write: impl FnOnce(&mut Printer)) {
    p.with_variables(to_subs(variables), write);
}
