//! Variables that several templates use.

use protoc_rs_generator::{sub, Printer};

/// Variables for templates.
#[derive(Debug, Default)]
pub struct Variables(Vec<(&'static str, String)>);

impl Variables {
    /// Adds a variable that is not there yet.
    pub fn add(&mut self, name: &'static str, value: impl Into<String>) {
        self.0.push((name, value.into()));
    }

    /// Lets templates use the variables while a function runs.
    pub fn with(&self, p: &mut Printer, write: impl FnOnce(&mut Printer)) {
        let variables = self.0.iter().map(|(name, value)| sub(*name, value));
        p.with_variables(variables.collect(), write);
    }
}
