//! `--encode`, `--decode` and `--decode_raw`.

use protoc_rs_analyzer::dynamic::DynamicMessage;
use protoc_rs_analyzer::pool::{DescriptorPool, FieldId, MessageId, Symbol};
use protoc_rs_analyzer::text_format::{self, TypeFinder};
use protoc_rs_analyzer::{Diagnostic, DiagnosticSink, PoolBuilder, Severity};
use protoc_rs_schema::UnknownFieldSet;
use std::io::{Read, Write};

use crate::error_printer::{ErrorFormat, ErrorPrinter};
use crate::Failed;

const ANY_URL_PREFIXES: [&str; 2] = ["type.googleapis.com/", "type.googleprod.com/"];

/// Finds extensions and message types in a pool.
pub(crate) struct PoolTypes<'p>(pub(crate) &'p DescriptorPool);

impl TypeFinder for PoolTypes<'_> {
    fn pool(&self) -> &DescriptorPool {
        self.0
    }

    fn find_extension(&mut self, message: MessageId, name: &str) -> Option<FieldId> {
        match self.0.find_symbol(name)? {
            Symbol::Field(id) => {
                let field = &self.0[id];
                let is_match = field.is_extension && field.containing_type == Some(message);
                is_match.then_some(id)
            }
            Symbol::Message(id) if self.0.is_message_set(message) => {
                let mut extensions = self.0[id].extensions.iter().copied();
                extensions.find(|extension| {
                    let field = &self.0[*extension];
                    field.containing_type == Some(message) && field.message_type == Some(id)
                })
            }
            _ => None,
        }
    }

    fn find_any_type(&mut self, url_prefix: &str, name: &str) -> Option<MessageId> {
        let is_known = ANY_URL_PREFIXES.contains(&url_prefix);
        self.0.find_message(name).filter(|_| is_known)
    }
}

fn read_input() -> Result<Vec<u8>, Failed> {
    let mut input = Vec::new();
    match std::io::stdin().read_to_end(&mut input) {
        Ok(_) => Ok(input),
        Err(_) => Err(input_error()),
    }
}

fn input_error() -> Failed {
    eprintln!("Failed to parse input.");
    Failed
}

fn write_output(output: &[u8]) -> Result<(), Failed> {
    let mut stdout = std::io::stdout();
    let result = stdout.write_all(output).and_then(|()| stdout.flush());
    result.map_err(|_| {
        eprintln!("output: I/O error.");
        Failed
    })
}

pub(crate) fn decode_raw() -> Result<(), Failed> {
    let fields = UnknownFieldSet::from_bytes(&read_input()?).map_err(|_| input_error())?;
    write_output(text_format::print_unknown_fields(&fields).as_bytes())
}

fn find_type(builder: &mut PoolBuilder, name: &str) -> Result<MessageId, Failed> {
    match builder.find_symbol(name) {
        Some(Symbol::Message(id)) => Ok(id),
        _ => {
            eprintln!("Type not defined: {name}");
            Err(Failed)
        }
    }
}

/// Prints a warning about missing required fields.
fn check_required(
    pool: &DescriptorPool,
    message: &DynamicMessage,
    fatal_warnings: bool,
) -> Result<(), Failed> {
    let missing = message.missing_required_fields(pool);
    if missing.is_empty() {
        return Ok(());
    }
    eprintln!(
        "warning:  Input message is missing required fields:  {}",
        missing.join(", ")
    );
    if fatal_warnings {
        return Err(Failed);
    }
    Ok(())
}

fn print_invalid_utf8(field: &str, action: &str) {
    eprintln!(
        "String field '{field}' contains invalid UTF-8 data when {action} a protocol buffer. Use \
         the 'bytes' type if you intend to send raw bytes. "
    );
}

pub(crate) fn decode(
    builder: &mut PoolBuilder,
    type_name: &str,
    fatal_warnings: bool,
) -> Result<(), Failed> {
    let message_type = find_type(builder, type_name)?;
    let input = read_input()?;
    let pool = builder.pool();
    let message = DynamicMessage::from_bytes(pool, message_type, &input);
    let message = message.map_err(|_| input_error())?;
    if let Some(field) = message.invalid_utf8_fields(pool).first() {
        print_invalid_utf8(field, "parsing");
        return Err(input_error());
    }
    let required = check_required(pool, &message, fatal_warnings);
    write_output(text_format::print(pool, &message).as_bytes())?;
    required
}

pub(crate) fn encode(
    builder: &mut PoolBuilder,
    type_name: &str,
    format: ErrorFormat,
    is_deterministic: bool,
    fatal_warnings: bool,
) -> Result<(), Failed> {
    let message_type = find_type(builder, type_name)?;
    let input = read_input()?;
    let pool = builder.pool();
    let parsed = text_format::parse_partial(&mut PoolTypes(pool), message_type, &input);
    let printer = ErrorPrinter::new(format, None);
    for error in parsed.1 {
        printer.report(Diagnostic {
            file: "input".to_string(),
            line: error.line,
            column: error.column,
            severity: match error.is_warning {
                true => Severity::Warning,
                false => Severity::Error,
            },
            message: error.message,
        });
    }
    let mut message = parsed.0.ok_or_else(input_error)?;
    let required = check_required(pool, &message, fatal_warnings);
    if is_deterministic {
        message.sort_maps(pool);
    }
    for field in message.invalid_utf8_fields(pool) {
        print_invalid_utf8(&field, "serializing");
    }
    write_output(&message.to_bytes(pool))?;
    required
}
