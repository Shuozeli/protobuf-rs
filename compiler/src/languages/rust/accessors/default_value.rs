//! Default values as Rust expressions.

use super::Accessors;
use crate::analyzer::pool::DefaultValue;
use crate::generator::number_format::{simple_dtoa, simple_ftoa};
use crate::languages::rust::entry_point::c_hex_escape;
use crate::languages::rust::names::enum_value_name;

/// Names of the values that have no literals.
fn non_finite_name(value: f64) -> &'static str {
    if value.is_nan() {
        "NAN"
    } else if value > 0.0 {
        "INFINITY"
    } else {
        "NEG_INFINITY"
    }
}

impl Accessors<'_> {
    pub(super) fn default_value(&self) -> String {
        let pool = self.ctx.pool;
        match &self.field.default_value {
            DefaultValue::Int32(value) => format!("{value}i32"),
            DefaultValue::Int64(value) => format!("{value}i64"),
            DefaultValue::Uint32(value) => format!("{value}u32"),
            DefaultValue::Uint64(value) => format!("{value}u64"),
            DefaultValue::Double(value) if value.is_finite() => {
                format!("{}f64", simple_dtoa(*value))
            }
            DefaultValue::Double(value) => format!("f64::{}", non_finite_name(*value)),
            DefaultValue::Float(value) if value.is_finite() => {
                format!("{}f32", simple_ftoa(*value))
            }
            DefaultValue::Float(value) => format!("f32::{}", non_finite_name(f64::from(*value))),
            DefaultValue::Bool(value) => value.to_string(),
            DefaultValue::String(value) => format!("b\"{}\"", c_hex_escape(value)),
            DefaultValue::Enum(value) => {
                let path = self.ctx.type_path(self.field);
                format!("{path}::{}", enum_value_name(pool, *value))
            }
            DefaultValue::Unset => String::new(),
        }
    }
}
