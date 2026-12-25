//! Parser for `.proto` files.
//!
//! A port of protoc's parser: it accepts the same files, reports the same
//! messages at the same positions, continues after an error where protoc does,
//! and records the same `SourceCodeInfo`. Options stay uninterpreted, names are
//! not resolved.

use crate::schema::{
    DescriptorProto, Edition, EnumDescriptorProto, EnumReservedRange, EnumValueDescriptorProto,
    ExtensionRange, FieldDescriptorProto, FieldLabel, FieldType, FileDescriptorProto,
    MethodDescriptorProto, NamePart, OneofDescriptorProto, ReservedRange, ServiceDescriptorProto,
    SourceCodeInfo, UninterpretedOption, Visibility,
};
use std::collections::HashSet;

use crate::parser::location::{ErrorLocation, LocationId, LocationRecorder, SourceLocationTable};
use crate::parser::number_format::{c_escape, simple_dtoa};
use crate::parser::tokenizer::{
    is_identifier, parse_float, parse_integer, parse_string_append, Diagnostic, Token, TokenKind,
    Tokenizer,
};

/// Largest allowed field number.
const MAX_FIELD_NUMBER: i32 = (1 << 29) - 1;
/// Messages may be nested this deep.
const MAX_MESSAGE_NESTING: usize = 32;
/// End of a range written as `max`, replaced once the message is complete.
const MAX_RANGE_SENTINEL: i32 = -1;

/// Everything known about a file after parsing it.
#[derive(Debug, Clone, PartialEq)]
pub struct ParsedFile {
    /// Incomplete if `diagnostics` has errors.
    pub file: FileDescriptorProto,
    pub locations: SourceLocationTable,
    pub diagnostics: Vec<Diagnostic>,
    /// `proto2`, `proto3` or `editions`; without a statement in the file it is
    /// `proto2`.
    pub syntax: String,
    has_syntax_errors: bool,
}

impl ParsedFile {
    pub fn has_errors(&self) -> bool {
        self.diagnostics.iter().any(|d| !d.is_warning)
    }

    /// Whether statements have errors. Other errors are in single tokens.
    pub fn has_syntax_errors(&self) -> bool {
        self.has_syntax_errors
    }
}

/// How to treat the `syntax` or `edition` statement at the start of a file.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct ParseOptions {
    /// A file without the statement has an error.
    pub require_syntax: bool,
    /// Only read this statement. Any name is fine then.
    pub stop_after_syntax: bool,
}

/// Parses a file and collects all errors.
pub fn parse_file(source: &[u8]) -> ParsedFile {
    parse_tokens(&mut Tokenizer::new(source), ParseOptions::default())
}

/// Parses what is left of the input of a tokenizer.
pub fn parse_tokens(input: &mut Tokenizer, options: ParseOptions) -> ParsedFile {
    let mut parser = Parser::new(input, options);
    let mut file = FileDescriptorProto::default();
    parser.parse(&mut file);
    file.source_code_info = Some(SourceCodeInfo {
        location: std::mem::take(&mut parser.recorder.locations),
        ..Default::default()
    });
    ParsedFile {
        file,
        locations: parser.recorder.table,
        diagnostics: parser.input.take_diagnostics(),
        syntax: parser.syntax_name,
        has_syntax_errors: parser.has_errors,
    }
}

/// The current statement cannot be parsed further. The reason was recorded as
/// a diagnostic.
struct Abort;

type Step<T = ()> = Result<T, Abort>;

#[derive(Clone, Copy, PartialEq, Eq)]
enum Syntax {
    Proto2,
    Proto3,
    Editions,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum OptionStyle {
    /// `name = value` inside brackets.
    Assignment,
    /// `option name = value;`
    Statement,
}

/// Built-in type or name of a message or enum.
enum TypeRef {
    Builtin(FieldType),
    Named(String),
}

impl TypeRef {
    fn apply_to(self, field: &mut FieldDescriptorProto) {
        match self {
            Self::Builtin(builtin) => field.r#type = Some(builtin),
            Self::Named(name) => field.type_name = Some(name),
        }
    }
}

struct MapField {
    key: TypeRef,
    value: TypeRef,
}

/// Field numbers of the `reserved` lists and texts for one kind of element.
struct ReservedKind {
    range_field: i32,
    name_field: i32,
    expected_literal: &'static str,
    expected_identifier: &'static str,
}

const MESSAGE_RESERVED: ReservedKind = ReservedKind {
    range_field: 9,
    name_field: 10,
    expected_literal: "Expected field name string literal.",
    expected_identifier: "Expected field name identifier.",
};

const ENUM_RESERVED: ReservedKind = ReservedKind {
    range_field: 4,
    name_field: 5,
    expected_literal: "Expected enum value string literal.",
    expected_identifier: "Expected enum value identifier.",
};

struct Parser<'t, 'a> {
    input: &'t mut Tokenizer<'a>,
    options: ParseOptions,
    recorder: LocationRecorder,
    syntax: Syntax,
    edition: Edition,
    syntax_name: String,
    has_errors: bool,
    /// Nesting levels left before a message is too deep.
    remaining_depth: usize,
    upcoming_doc_comments: String,
    upcoming_detached_comments: Vec<String>,
}

fn builtin_type(name: &[u8]) -> Option<FieldType> {
    let name = std::str::from_utf8(name).ok()?;
    match name {
        "group" => Some(FieldType::Group),
        _ => FieldType::from_proto_name(name),
    }
}

/// Integer types of the unstable edition, where the plain names are fixed-width
/// on the wire.
fn unstable_builtin_type(name: &[u8]) -> Option<FieldType> {
    match name {
        b"uint64" => Some(FieldType::Fixed64),
        b"uint32" => Some(FieldType::Fixed32),
        b"int64" => Some(FieldType::Sfixed64),
        b"int32" => Some(FieldType::Sfixed32),
        b"varint32" => Some(FieldType::Int32),
        b"varint64" => Some(FieldType::Int64),
        b"uvarint32" => Some(FieldType::Uint32),
        b"uvarint64" => Some(FieldType::Uint64),
        b"zigzag32" => Some(FieldType::Sint32),
        b"zigzag64" => Some(FieldType::Sint64),
        b"double" | b"float" | b"bool" | b"string" | b"bytes" | b"group" => builtin_type(name),
        _ => None,
    }
}

fn obsolete_type_replacement(name: &[u8]) -> Option<&'static str> {
    match name {
        b"fixed32" => Some("uint32"),
        b"fixed64" => Some("uint64"),
        b"sfixed32" => Some("int32"),
        b"sfixed64" => Some("int64"),
        b"sint32" => Some("zigzag32"),
        b"sint64" => Some("zigzag64"),
        _ => None,
    }
}

/// Name of the message generated for a map field: `foo_bar` -> `FooBarEntry`.
fn map_entry_name(field_name: &str) -> String {
    let mut name = String::with_capacity(field_name.len() + 5);
    let mut capitalize = true;
    for c in field_name.chars() {
        if c == '_' {
            capitalize = true;
        } else if capitalize {
            name.push(c.to_ascii_uppercase());
            capitalize = false;
        } else {
            name.push(c);
        }
    }
    name + "Entry"
}

fn lossy(bytes: Vec<u8>) -> String {
    String::from_utf8(bytes).unwrap_or_else(|e| String::from_utf8_lossy(e.as_bytes()).into_owned())
}

/// True for an option written as the single plain name `name`.
fn is_plain_option(option: &UninterpretedOption, name: &str) -> bool {
    matches!(option.name.as_slice(), [part] if !part.is_extension && part.name_part.as_deref() == Some(name))
}

impl<'t, 'a> Parser<'t, 'a> {
    fn new(input: &'t mut Tokenizer<'a>, options: ParseOptions) -> Self {
        Self {
            input,
            options,
            recorder: LocationRecorder::default(),
            syntax: Syntax::Proto2,
            edition: Edition::UNKNOWN,
            syntax_name: String::new(),
            has_errors: false,
            remaining_depth: MAX_MESSAGE_NESTING,
            upcoming_doc_comments: String::new(),
            upcoming_detached_comments: Vec::new(),
        }
    }

    // ---------------------------------------------------------------- tokens

    fn looking_at(&self, text: &str) -> bool {
        self.input.current_text() == text.as_bytes()
    }

    fn looking_at_kind(&self, kind: TokenKind) -> bool {
        self.input.current().kind == kind
    }

    fn at_end(&self) -> bool {
        self.looking_at_kind(TokenKind::End)
    }

    fn try_consume(&mut self, text: &str) -> bool {
        let found = self.looking_at(text);
        if found {
            self.input.advance();
        }
        found
    }

    fn consume(&mut self, text: &str) -> Step {
        if self.try_consume(text) {
            Ok(())
        } else {
            self.fail(format!("Expected \"{text}\"."))
        }
    }

    fn consume_or(&mut self, text: &str, error: &str) -> Step {
        if self.try_consume(text) {
            Ok(())
        } else {
            self.fail(error)
        }
    }

    fn consume_identifier(&mut self, error: &str) -> Step<String> {
        if !self.looking_at_kind(TokenKind::Identifier) {
            return self.fail(error);
        }
        let text = self.input.current_text_lossy().into_owned();
        self.input.advance();
        Ok(text)
    }

    fn consume_integer(&mut self, max: u64, error: &str) -> Step<u64> {
        if !self.looking_at_kind(TokenKind::Integer) {
            return self.fail(error);
        }
        let value = parse_integer(self.input.current_text(), max);
        if value.is_none() {
            self.error("Integer out of range.");
        }
        self.input.advance();
        Ok(value.unwrap_or(0))
    }

    fn consume_int32(&mut self, error: &str) -> Step<i32> {
        Ok(self.consume_integer(i32::MAX as u64, error)? as i32)
    }

    fn consume_signed_int32(&mut self, error: &str) -> Step<i32> {
        if self.try_consume("-") {
            let value = self.consume_integer(i32::MAX as u64 + 1, error)?;
            Ok((value as i32).wrapping_neg())
        } else {
            self.consume_int32(error)
        }
    }

    fn consume_number(&mut self, error: &str) -> Step<f64> {
        let text = self.input.current_text();
        let value = match self.input.current().kind {
            TokenKind::Float => parse_float(text),
            TokenKind::Integer => match parse_integer(text, u64::MAX) {
                Some(value) => value as f64,
                None if text.starts_with(b"0") => {
                    self.error("Integer out of range.");
                    0.0
                }
                // A decimal integer that does not fit still is a valid double.
                None => parse_float(text),
            },
            _ if text == b"inf" => f64::INFINITY,
            _ if text == b"nan" => f64::NAN,
            _ => return self.fail(error),
        };
        self.input.advance();
        Ok(value)
    }

    /// One or more adjacent string tokens.
    fn consume_string(&mut self, error: &str) -> Step<Vec<u8>> {
        if !self.looking_at_kind(TokenKind::String) {
            return self.fail(error);
        }
        let mut value = Vec::new();
        while self.looking_at_kind(TokenKind::String) {
            parse_string_append(self.input.current_text(), &mut value);
            self.input.advance();
        }
        Ok(value)
    }

    /// Consumes a token that starts or ends a declaration, and attaches the
    /// comments around it: those before go to `location`, those after are kept
    /// for the next declaration.
    fn try_consume_end_of_declaration(&mut self, text: &str, location: Option<LocationId>) -> bool {
        if !self.looking_at(text) {
            return false;
        }
        let comments = self.input.next_with_comments();
        let leading = std::mem::replace(&mut self.upcoming_doc_comments, comments.next_leading);
        if let Some(location) = location {
            let detached =
                std::mem::replace(&mut self.upcoming_detached_comments, comments.detached);
            let entry = self.recorder.entry_mut(location);
            entry.leading_comments = (!leading.is_empty()).then_some(leading);
            entry.trailing_comments =
                (!comments.previous_trailing.is_empty()).then_some(comments.previous_trailing);
            entry.leading_detached_comments.extend(detached);
        } else if text == "}" {
            self.upcoming_detached_comments = comments.detached;
        } else {
            self.upcoming_detached_comments.extend(comments.detached);
        }
        true
    }

    fn consume_end_of_declaration(&mut self, text: &str, location: Option<LocationId>) -> Step {
        if self.try_consume_end_of_declaration(text, location) {
            Ok(())
        } else {
            self.fail(format!("Expected \"{text}\"."))
        }
    }

    // ---------------------------------------------------------------- errors

    fn error(&mut self, message: impl Into<String>) {
        let token = *self.input.current();
        self.error_at(&token, message);
    }

    fn error_at(&mut self, token: &Token, message: impl Into<String>) {
        self.error_at_position(token.line, token.column, message);
    }

    fn error_at_position(&mut self, line: i32, column: i32, message: impl Into<String>) {
        self.has_errors = true;
        self.input.error(line, column, message);
    }

    fn fail<T>(&mut self, message: impl Into<String>) -> Step<T> {
        self.error(message);
        Err(Abort)
    }

    /// Skips to the end of the current statement, including its block.
    fn skip_statement(&mut self) {
        while !self.at_end() {
            if self.looking_at_kind(TokenKind::Symbol) {
                if self.try_consume_end_of_declaration(";", None) {
                    return;
                }
                if self.try_consume("{") {
                    self.skip_rest_of_block();
                    return;
                }
                if self.looking_at("}") {
                    return;
                }
            }
            self.input.advance();
        }
    }

    fn skip_rest_of_block(&mut self) {
        let mut depth = 1;
        while !self.at_end() {
            if self.looking_at_kind(TokenKind::Symbol) {
                if self.try_consume_end_of_declaration("}", None) {
                    depth -= 1;
                    if depth == 0 {
                        return;
                    }
                } else if self.try_consume("{") {
                    depth += 1;
                }
            }
            self.input.advance();
        }
    }

    // ------------------------------------------------------------- locations

    fn open(&mut self, parent: LocationId, path: &[i32]) -> LocationId {
        self.recorder.open(Some(parent), path, self.input.current())
    }

    fn close(&mut self, location: LocationId) {
        self.recorder.close(location, self.input.previous());
    }

    /// Remembers the start of `location` for messages about its own element.
    fn record(&mut self, location: LocationId, kind: ErrorLocation) {
        let element = self.recorder.path(location).to_vec();
        self.recorder.record(location, &element, kind);
    }

    /// Remembers the start of `location` for messages about `owner`.
    fn record_for(&mut self, location: LocationId, owner: LocationId, kind: ErrorLocation) {
        let element = self.recorder.path(owner).to_vec();
        self.recorder.record(location, &element, kind);
    }

    /// Records an entry that covers exactly one token.
    fn token_location(&mut self, parent: LocationId, path: &[i32], token: &Token) -> LocationId {
        let location = self.open(parent, path);
        self.recorder.start_at(location, token);
        self.recorder.end_at(location, token);
        location
    }

    // ------------------------------------------------------------------ file

    fn parse(&mut self, file: &mut FileDescriptorProto) {
        if self.looking_at_kind(TokenKind::Start) {
            let comments = self.input.next_with_comments();
            self.upcoming_doc_comments = comments.next_leading;
            self.upcoming_detached_comments = comments.detached;
        }

        let root = self.recorder.open(None, &[], self.input.current());
        self.record(root, ErrorLocation::Other);
        let has_syntax = self.looking_at("syntax") || self.looking_at("edition");
        if self.options.require_syntax || has_syntax {
            if self.parse_syntax(file, root).is_err() {
                return;
            }
        } else if !self.options.stop_after_syntax {
            self.syntax_name = "proto2".to_string();
        }
        if self.options.stop_after_syntax {
            return;
        }

        while !self.at_end() {
            if self.parse_top_level_statement(file, root).is_err() {
                self.skip_statement();
                if self.looking_at("}") {
                    self.error("Unmatched \"}\".");
                    let comments = self.input.next_with_comments();
                    self.upcoming_doc_comments = comments.next_leading;
                    self.upcoming_detached_comments = comments.detached;
                }
            }
        }
        self.close(root);
    }

    fn parse_syntax(&mut self, file: &mut FileDescriptorProto, root: LocationId) -> Step {
        let location = self.open(root, &[12]);
        self.record_for(location, root, ErrorLocation::Editions);
        let has_edition = self.try_consume("edition");
        if !has_edition {
            self.consume_or(
                "syntax",
                "File must begin with an edition or syntax statement, e.g. 'edition = \"2023\";'.",
            )?;
        }
        self.consume("=")?;
        let token = *self.input.current();
        let name = lossy(self.consume_string("Expected syntax identifier.")?);
        self.consume_end_of_declaration(";", Some(location))?;

        if has_edition {
            let edition = Edition::from_name(&name).filter(|edition| {
                ![Edition::PROTO2, Edition::PROTO3, Edition::UNKNOWN].contains(edition)
            });
            let Some(edition) = edition else {
                self.error_at(&token, format!("Unknown edition \"{name}\"."));
                return Err(Abort);
            };
            self.syntax = Syntax::Editions;
            self.edition = edition;
            self.syntax_name = "editions".to_string();
            file.edition = Some(edition);
        } else {
            self.syntax_name.clone_from(&name);
            self.syntax = match name.as_str() {
                "proto2" => Syntax::Proto2,
                "proto3" => Syntax::Proto3,
                _ if self.options.stop_after_syntax => self.syntax,
                _ => {
                    self.error_at(
                        &token,
                        format!(
                            "Unrecognized syntax identifier \"{name}\".  This parser \
                             only recognizes \"proto2\" and \"proto3\"."
                        ),
                    );
                    return Err(Abort);
                }
            };
        }
        file.syntax = Some(self.syntax_name.clone());
        self.close(location);
        Ok(())
    }

    fn parse_top_level_statement(
        &mut self,
        file: &mut FileDescriptorProto,
        root: LocationId,
    ) -> Step {
        self.remaining_depth = MAX_MESSAGE_NESTING;
        if self.try_consume_end_of_declaration(";", None) {
            return Ok(());
        }
        let visibility = self.parse_visibility()?;
        if self.looking_at("message") {
            let location = self.open(root, &[4, file.message_type.len() as i32]);
            let mut message = DescriptorProto::default();
            let result = self.parse_message_definition(&mut message, visibility, location);
            file.message_type.push(message);
            self.close(location);
            result
        } else if self.looking_at("enum") {
            let location = self.open(root, &[5, file.enum_type.len() as i32]);
            let mut enum_type = EnumDescriptorProto::default();
            let result = self.parse_enum_definition(&mut enum_type, visibility, location);
            file.enum_type.push(enum_type);
            self.close(location);
            result
        } else if self.looking_at("service") {
            let location = self.open(root, &[6, file.service.len() as i32]);
            let mut service = ServiceDescriptorProto::default();
            let result = self.parse_service_definition(&mut service, location);
            file.service.push(service);
            self.close(location);
            result
        } else if self.looking_at("extend") {
            let location = self.open(root, &[7]);
            let result = self.parse_extend(
                &mut file.extension,
                &mut file.message_type,
                NestedTypes {
                    parent: root,
                    field: 4,
                },
                location,
            );
            self.close(location);
            result
        } else if self.looking_at("import") {
            self.parse_import(file, root)
        } else if self.looking_at("package") {
            self.parse_package(file, root)
        } else if self.looking_at("option") {
            let options = file.options.get_or_insert_with(Default::default);
            let location = self.open(root, &[8]);
            self.parse_option(
                &mut options.uninterpreted_option,
                location,
                OptionStyle::Statement,
            )?;
            self.close(location);
            Ok(())
        } else {
            self.fail("Expected top-level statement (e.g. \"message\").")
        }
    }

    fn parse_visibility(&mut self) -> Step<Option<Visibility>> {
        // Before edition 2024 these are ordinary identifiers.
        if self.edition <= Edition::V2023 {
            return Ok(None);
        }
        let visibility = if self.try_consume("export") {
            Visibility::Export
        } else if self.try_consume("local") {
            Visibility::Local
        } else {
            return Ok(None);
        };
        if !self.looking_at("message") && !self.looking_at("enum") {
            return self.fail(
                "'local' and 'export' visibility modifiers are valid only on 'message' and 'enum'",
            );
        }
        Ok(Some(visibility))
    }

    fn parse_package(&mut self, file: &mut FileDescriptorProto, root: LocationId) -> Step {
        if file.package.is_some() {
            self.error("Multiple package definitions.");
            file.package = None;
        }
        let location = self.open(root, &[2]);
        self.record_for(location, root, ErrorLocation::Name);
        self.consume("package")?;
        loop {
            let identifier = self.consume_identifier("Expected identifier.")?;
            let package = file.package.get_or_insert_with(String::new);
            package.push_str(&identifier);
            if !self.try_consume(".") {
                break;
            }
            package.push('.');
        }
        self.consume_end_of_declaration(";", Some(location))?;
        self.close(location);
        Ok(())
    }

    fn parse_import(&mut self, file: &mut FileDescriptorProto, root: LocationId) -> Step {
        const EXPECTED_NAME: &str = "Expected a string naming the file to import.";
        let start = *self.input.current();
        self.consume("import")?;
        if self.looking_at("option") {
            if self.edition < Edition::V2024 {
                self.error("option import is not supported before edition 2024.");
            }
            let location = self.open(root, &[15, file.option_dependency.len() as i32]);
            self.recorder.start_at(location, &start);
            self.consume("option")?;
            let name = lossy(self.consume_string(EXPECTED_NAME)?);
            self.recorder.record_import(location, &name);
            file.option_dependency.push(name);
            self.consume_end_of_declaration(";", Some(location))?;
            self.close(location);
            return Ok(());
        }

        let index = file.dependency.len() as i32;
        let location = self.open(root, &[3, index]);
        self.recorder.start_at(location, &start);
        if !file.option_dependency.is_empty() {
            self.error(
                "imports should precede any option imports to ensure proto files can roundtrip.",
            );
        }
        if self.looking_at("public") {
            let public = self.open(root, &[10, file.public_dependency.len() as i32]);
            self.consume("public")?;
            file.public_dependency.push(index);
            self.close(public);
        } else if self.looking_at("weak") {
            if self.edition >= Edition::V2024 {
                self.error(
                    "weak import is not supported in edition 2024 and above. Consider using \
                     option import instead.",
                );
            }
            let weak = self.open(root, &[11, file.weak_dependency.len() as i32]);
            self.recorder.record_import(weak, "weak");
            self.consume("weak")?;
            file.weak_dependency.push(index);
            self.close(weak);
        }
        let name = lossy(self.consume_string(EXPECTED_NAME)?);
        self.recorder.record_import(location, &name);
        file.dependency.push(name);
        self.consume_end_of_declaration(";", Some(location))?;
        self.close(location);
        Ok(())
    }

    // -------------------------------------------------------------- messages

    fn parse_message_definition(
        &mut self,
        message: &mut DescriptorProto,
        visibility: Option<Visibility>,
        location: LocationId,
    ) -> Step {
        self.nested(|parser| {
            parser.consume("message")?;
            let name = parser.open(location, &[1]);
            parser.record_for(name, location, ErrorLocation::Name);
            message.name = Some(parser.consume_identifier("Expected message name.")?);
            parser.close(name);
            parser.parse_message_block(message, location)?;
            if parser.syntax == Syntax::Proto3 {
                generate_synthetic_oneofs(message);
            }
            message.visibility = visibility;
            Ok(())
        })
    }

    /// Runs `body` one message level deeper.
    fn nested(&mut self, body: impl FnOnce(&mut Self) -> Step) -> Step {
        self.remaining_depth -= 1;
        let result = if self.remaining_depth == 0 {
            self.fail("Reached maximum recursion limit for nested messages.")
        } else {
            body(self)
        };
        self.remaining_depth += 1;
        result
    }

    fn parse_message_block(&mut self, message: &mut DescriptorProto, location: LocationId) -> Step {
        self.consume_end_of_declaration("{", Some(location))?;
        while !self.try_consume_end_of_declaration("}", None) {
            if self.at_end() {
                return self.fail("Reached end of input in message definition (missing '}').");
            }
            if self.parse_message_statement(message, location).is_err() {
                self.skip_statement();
            }
        }
        adjust_max_ranges(message);
        self.validate_message(message, location)
    }

    fn validate_message(&mut self, message: &DescriptorProto, location: LocationId) -> Step {
        let Some(options) = &message.options else {
            return Ok(());
        };
        for (index, option) in options.uninterpreted_option.iter().enumerate() {
            let starts_with_map_entry = option.name.first().is_some_and(|part| {
                !part.is_extension && part.name_part.as_deref() == Some("map_entry")
            });
            if starts_with_map_entry {
                let mut path = self.recorder.path(location).to_vec();
                path.extend([7, 999, index as i32]);
                let (line, column) = self
                    .recorder
                    .table
                    .find(&path, ErrorLocation::OptionName)
                    .unwrap_or((-1, 0));
                self.error_at_position(
                    line,
                    column,
                    "map_entry should not be set explicitly. Use map<KeyType, ValueType> instead.",
                );
                return Err(Abort);
            }
        }
        Ok(())
    }

    fn parse_message_statement(
        &mut self,
        message: &mut DescriptorProto,
        message_location: LocationId,
    ) -> Step {
        if self.try_consume_end_of_declaration(";", None) {
            return Ok(());
        }
        let nested_types = NestedTypes {
            parent: message_location,
            field: 3,
        };
        let visibility = self.parse_visibility()?;
        if self.looking_at("message") {
            let location = self.open(message_location, &[3, message.nested_type.len() as i32]);
            let mut nested = DescriptorProto::default();
            let result = self.parse_message_definition(&mut nested, visibility, location);
            message.nested_type.push(nested);
            self.close(location);
            result
        } else if self.looking_at("enum") {
            let location = self.open(message_location, &[4, message.enum_type.len() as i32]);
            let mut enum_type = EnumDescriptorProto::default();
            let result = self.parse_enum_definition(&mut enum_type, visibility, location);
            message.enum_type.push(enum_type);
            self.close(location);
            result
        } else if self.looking_at("extensions") {
            let location = self.open(message_location, &[5]);
            self.parse_extensions(message, location)?;
            self.close(location);
            Ok(())
        } else if self.looking_at("reserved") {
            self.parse_message_reserved(message, message_location)
        } else if self.looking_at("extend") {
            let location = self.open(message_location, &[6]);
            let result = self.parse_extend(
                &mut message.extension,
                &mut message.nested_type,
                nested_types,
                location,
            );
            self.close(location);
            result
        } else if self.looking_at("option") {
            let options = message.options.get_or_insert_with(Default::default);
            let location = self.open(message_location, &[7]);
            self.parse_option(
                &mut options.uninterpreted_option,
                location,
                OptionStyle::Statement,
            )?;
            self.close(location);
            Ok(())
        } else if self.looking_at("oneof") {
            self.parse_oneof(message, message_location)
        } else {
            let location = self.open(message_location, &[2, message.field.len() as i32]);
            let mut field = FieldDescriptorProto::default();
            let result = self.parse_message_field(
                &mut field,
                &mut message.nested_type,
                nested_types,
                location,
            );
            message.field.push(field);
            self.close(location);
            result
        }
    }

    // ---------------------------------------------------------------- fields

    fn parse_message_field(
        &mut self,
        field: &mut FieldDescriptorProto,
        messages: &mut Vec<DescriptorProto>,
        nested_types: NestedTypes,
        location: LocationId,
    ) -> Step {
        if let Some(label) = self.parse_label(location)? {
            field.label = Some(label);
            if label == FieldLabel::Optional && self.syntax == Syntax::Proto3 {
                field.proto3_optional = Some(true);
            }
        }
        self.parse_message_field_no_label(field, messages, nested_types, location)
    }

    fn parse_label(&mut self, field_location: LocationId) -> Step<Option<FieldLabel>> {
        let label = if self.looking_at("optional") {
            FieldLabel::Optional
        } else if self.looking_at("repeated") {
            FieldLabel::Repeated
        } else if self.looking_at("required") {
            FieldLabel::Required
        } else {
            return Ok(None);
        };
        if self.syntax == Syntax::Editions {
            match label {
                FieldLabel::Optional => self.error(
                    "Label \"optional\" is not supported in editions. By default, all singular \
                     fields have presence unless features.field_presence is set.",
                ),
                FieldLabel::Required => self.error(
                    "Label \"required\" is not supported in editions, use \
                     features.field_presence = LEGACY_REQUIRED.",
                ),
                FieldLabel::Repeated => {}
            }
        }
        let location = self.open(field_location, &[4]);
        self.input.advance();
        self.close(location);
        Ok(Some(label))
    }

    fn parse_message_field_no_label(
        &mut self,
        field: &mut FieldDescriptorProto,
        messages: &mut Vec<DescriptorProto>,
        nested_types: NestedTypes,
        location: LocationId,
    ) -> Step {
        let map_field = self.parse_field_type(field, location)?;

        let name_token = *self.input.current();
        let name = self.open(location, &[1]);
        self.record_for(name, location, ErrorLocation::Name);
        field.name = Some(self.consume_identifier("Expected field name.")?);
        self.close(name);
        self.consume_or("=", "Missing field number.")?;

        let number = self.open(location, &[3]);
        self.record_for(number, location, ErrorLocation::Number);
        field.number = Some(self.consume_int32("Expected field number.")?);
        self.close(number);

        self.parse_field_options(field, location)?;
        if field.r#type == Some(FieldType::Group) {
            self.parse_group_body(field, messages, nested_types, location, &name_token)?;
        } else {
            self.consume_end_of_declaration(";", Some(location))?;
        }
        if let Some(map_field) = map_field {
            messages.push(generate_map_entry(map_field, field));
        }
        Ok(())
    }

    fn parse_field_type(
        &mut self,
        field: &mut FieldDescriptorProto,
        field_location: LocationId,
    ) -> Step<Option<MapField>> {
        // The path gets its last component once the kind of type is known.
        let location = self.open(field_location, &[]);
        self.record_for(location, field_location, ErrorLocation::Type);
        let mut type_ref = None;
        if self.try_consume("map") {
            if self.looking_at("<") {
                let map_field = self.parse_map_type(field)?;
                self.recorder.add_path(location, 6);
                self.close(location);
                return Ok(Some(map_field));
            }
            type_ref = Some(TypeRef::Named("map".to_string()));
        }
        if field.label.is_none() {
            if self.syntax == Syntax::Proto2 {
                self.error("Expected \"required\", \"optional\", or \"repeated\".");
            }
            field.label = Some(FieldLabel::Optional);
        }
        let type_ref = match type_ref {
            Some(type_ref) => type_ref,
            None => self.parse_type()?,
        };
        let path_component = match type_ref {
            TypeRef::Builtin(_) => 5,
            TypeRef::Named(_) => 6,
        };
        self.recorder.add_path(location, path_component);
        type_ref.apply_to(field);
        self.close(location);
        Ok(None)
    }

    fn parse_map_type(&mut self, field: &mut FieldDescriptorProto) -> Step<MapField> {
        if field.oneof_index.is_some() {
            return self.fail("Map fields are not allowed in oneofs.");
        }
        if field.label.is_some() {
            return self
                .fail("Field labels (required/optional/repeated) are not allowed on map fields.");
        }
        if field.extendee.is_some() {
            return self.fail("Map fields are not allowed to be extensions.");
        }
        field.label = Some(FieldLabel::Repeated);
        self.consume("<")?;
        let key = self.parse_type()?;
        self.consume(",")?;
        let value = self.parse_type()?;
        self.consume(">")?;
        Ok(MapField { key, value })
    }

    fn parse_group_body(
        &mut self,
        field: &mut FieldDescriptorProto,
        messages: &mut Vec<DescriptorProto>,
        nested_types: NestedTypes,
        field_location: LocationId,
        name_token: &Token,
    ) -> Step {
        let location = self.open(
            nested_types.parent,
            &[nested_types.field, messages.len() as i32],
        );
        self.recorder.start_at_location(location, field_location);
        let group_name = field.name.clone().unwrap_or_default();
        let name = self.token_location(location, &[1], name_token);
        self.record_for(name, location, ErrorLocation::Name);
        self.token_location(field_location, &[6], name_token);

        if !group_name.starts_with(|c: char| c.is_ascii_uppercase()) {
            self.error_at(name_token, "Group names must start with a capital letter.");
        }
        field.name = Some(group_name.to_ascii_lowercase());
        field.type_name = Some(group_name.clone());

        let mut group = DescriptorProto {
            name: Some(group_name),
            ..Default::default()
        };
        let result = if self.looking_at("{") {
            self.nested(|parser| parser.parse_message_block(&mut group, location))
        } else {
            self.fail("Missing group body.")
        };
        messages.push(group);
        self.close(location);
        result
    }

    fn uses_fixed_wire_integers(&self) -> bool {
        self.syntax == Syntax::Editions && self.edition == Edition::UNSTABLE
    }

    fn parse_type(&mut self) -> Step<TypeRef> {
        let text = self.input.current_text();
        let builtin = if self.uses_fixed_wire_integers() {
            unstable_builtin_type(text)
        } else {
            builtin_type(text)
        };
        if let Some(builtin) = builtin {
            if self.syntax == Syntax::Editions && builtin == FieldType::Group {
                self.error(
                    "Group syntax is no longer supported in editions. To get group behavior you \
                     can specify features.message_encoding = DELIMITED on a message field.",
                );
            }
            self.input.advance();
            return Ok(TypeRef::Builtin(builtin));
        }
        if self.uses_fixed_wire_integers() {
            if let Some(replacement) = obsolete_type_replacement(text) {
                self.error(format!(
                    "Type '{}' is obsolete in unstable editions, use '{replacement}' instead.",
                    String::from_utf8_lossy(text)
                ));
                self.input.advance();
                return Ok(TypeRef::Builtin(FieldType::Int32));
            }
        }
        self.parse_user_defined_type().map(TypeRef::Named)
    }

    fn parse_user_defined_type(&mut self) -> Step<String> {
        if builtin_type(self.input.current_text()).is_some() {
            self.error("Expected message type.");
            let name = self.input.current_text_lossy().into_owned();
            self.input.advance();
            return Ok(name);
        }
        let mut name = String::new();
        if self.try_consume(".") {
            name.push('.');
        }
        name.push_str(&self.consume_identifier("Expected type name.")?);
        while self.try_consume(".") {
            name.push('.');
            name.push_str(&self.consume_identifier("Expected identifier.")?);
        }
        Ok(name)
    }

    fn parse_field_options(
        &mut self,
        field: &mut FieldDescriptorProto,
        field_location: LocationId,
    ) -> Step {
        if !self.looking_at("[") {
            return Ok(());
        }
        let location = self.open(field_location, &[8]);
        self.consume("[")?;
        loop {
            if self.looking_at("default") {
                self.parse_default_assignment(field, field_location)?;
            } else if self.looking_at("json_name") {
                self.parse_json_name(field, field_location)?;
            } else {
                let options = field.options.get_or_insert_with(Default::default);
                self.parse_option(
                    &mut options.uninterpreted_option,
                    location,
                    OptionStyle::Assignment,
                )?;
            }
            if !self.try_consume(",") {
                break;
            }
        }
        self.consume("]")?;
        self.close(location);
        Ok(())
    }

    fn parse_default_assignment(
        &mut self,
        field: &mut FieldDescriptorProto,
        field_location: LocationId,
    ) -> Step {
        if field.default_value.is_some() {
            self.error("Already set option \"default\".");
            field.default_value = None;
        }
        self.consume("default")?;
        self.consume("=")?;
        let location = self.open(field_location, &[7]);
        self.record_for(location, field_location, ErrorLocation::DefaultValue);
        field.default_value = Some(String::new());
        field.default_value = Some(self.parse_default_value(field.r#type)?);
        self.close(location);
        Ok(())
    }

    fn parse_default_value(&mut self, field_type: Option<FieldType>) -> Step<String> {
        const EXPECTED_INTEGER: &str = "Expected integer for field default value.";
        let Some(field_type) = field_type else {
            // Probably an enum. Whether it is one is only known later.
            let text = self.input.current_text_lossy().into_owned();
            self.input.advance();
            return Ok(text);
        };
        match field_type {
            FieldType::Int32
            | FieldType::Int64
            | FieldType::Sint32
            | FieldType::Sint64
            | FieldType::Sfixed32
            | FieldType::Sfixed64 => {
                let mut max = match field_type {
                    FieldType::Int32 | FieldType::Sint32 | FieldType::Sfixed32 => i32::MAX as u64,
                    _ => i64::MAX as u64,
                };
                let negative = self.try_consume("-");
                if negative {
                    // Two's complement has one more negative value.
                    max += 1;
                }
                let value = self.consume_integer(max, EXPECTED_INTEGER)?;
                Ok(format!("{}{value}", if negative { "-" } else { "" }))
            }
            FieldType::Uint32 | FieldType::Uint64 | FieldType::Fixed32 | FieldType::Fixed64 => {
                let max = match field_type {
                    FieldType::Uint32 | FieldType::Fixed32 => u64::from(u32::MAX),
                    _ => u64::MAX,
                };
                if self.try_consume("-") {
                    self.error("Unsigned field can't have negative default value.");
                }
                Ok(self.consume_integer(max, EXPECTED_INTEGER)?.to_string())
            }
            FieldType::Float | FieldType::Double => {
                // The sign is kept separately so that "-nan" stays as written.
                let sign = if self.try_consume("-") { "-" } else { "" };
                let value = self.consume_number("Expected number.")?;
                Ok(format!("{sign}{}", simple_dtoa(value)))
            }
            FieldType::Bool => {
                if self.try_consume("true") {
                    Ok("true".to_string())
                } else if self.try_consume("false") {
                    Ok("false".to_string())
                } else {
                    self.fail("Expected \"true\" or \"false\".")
                }
            }
            FieldType::String => Ok(lossy(
                self.consume_string("Expected string for field default value.")?,
            )),
            FieldType::Bytes => Ok(c_escape(&self.consume_string("Expected string.")?)),
            FieldType::Enum => {
                self.consume_identifier("Expected enum identifier for field default value.")
            }
            FieldType::Message | FieldType::Group => {
                self.fail("Messages can't have default values.")
            }
        }
    }

    fn parse_json_name(
        &mut self,
        field: &mut FieldDescriptorProto,
        field_location: LocationId,
    ) -> Step {
        if field.json_name.is_some() {
            self.error("Already set option \"json_name\".");
            field.json_name = None;
        }
        let location = self.open(field_location, &[10]);
        self.record_for(location, field_location, ErrorLocation::OptionName);
        self.consume("json_name")?;
        self.consume("=")?;
        let value = self.open(location, &[]);
        self.record_for(value, field_location, ErrorLocation::OptionValue);
        field.json_name = Some(lossy(
            self.consume_string("Expected string for JSON name.")?,
        ));
        self.close(value);
        self.close(location);
        Ok(())
    }

    // --------------------------------------------------------------- options

    fn parse_option(
        &mut self,
        options: &mut Vec<UninterpretedOption>,
        options_location: LocationId,
        style: OptionStyle,
    ) -> Step {
        let location = self.open(options_location, &[999, options.len() as i32]);
        if style == OptionStyle::Statement {
            self.consume("option")?;
        }
        let mut option = UninterpretedOption::default();
        let result = self.parse_option_assignment(&mut option, location);
        options.push(option);
        result?;
        if style == OptionStyle::Statement {
            self.consume_end_of_declaration(";", Some(location))?;
        }
        self.close(location);
        Ok(())
    }

    fn parse_option_assignment(
        &mut self,
        option: &mut UninterpretedOption,
        location: LocationId,
    ) -> Step {
        let name = self.open(location, &[2]);
        self.record_for(name, location, ErrorLocation::OptionName);
        loop {
            let part = self.open(name, &[option.name.len() as i32]);
            option.name.push(self.parse_option_name_part(part)?);
            self.close(part);
            if !self.looking_at(".") {
                break;
            }
            self.consume(".")?;
        }
        self.close(name);
        self.consume("=")?;
        let value = self.open(location, &[]);
        self.record_for(value, location, ErrorLocation::OptionValue);
        self.parse_option_value(option, value)?;
        self.close(value);
        Ok(())
    }

    fn parse_option_name_part(&mut self, part: LocationId) -> Step<NamePart> {
        let is_extension = self.try_consume("(");
        let location = self.open(part, &[1]);
        // Stays missing for `()`, which is an error in later steps.
        let mut name_part = None;
        if !is_extension {
            name_part = Some(self.consume_identifier("Expected identifier.")?);
            self.close(location);
        } else {
            if self.looking_at_kind(TokenKind::Identifier) {
                name_part = Some(self.consume_identifier("Expected identifier.")?);
            }
            while self.try_consume(".") {
                let name = name_part.get_or_insert_with(String::new);
                name.push('.');
                name.push_str(&self.consume_identifier("Expected identifier.")?);
            }
            self.close(location);
            self.consume(")")?;
        }
        Ok(NamePart {
            name_part,
            is_extension,
            ..Default::default()
        })
    }

    fn parse_option_value(
        &mut self,
        option: &mut UninterpretedOption,
        location: LocationId,
    ) -> Step {
        let negative = self.try_consume("-");
        let kind = self.input.current().kind;
        match kind {
            TokenKind::End => {
                return self.fail("Unexpected end of stream while parsing option value.");
            }
            TokenKind::Identifier => {
                self.recorder.add_path(location, 3);
                let value = self.consume_identifier("Expected identifier.")?;
                if !negative {
                    option.identifier_value = Some(value);
                } else if value == "inf" {
                    option.double_value = Some(f64::NEG_INFINITY);
                } else if value == "nan" {
                    option.double_value = Some(f64::NAN);
                } else {
                    return self.fail("Identifier after '-' symbol must be inf or nan.");
                }
            }
            TokenKind::Integer | TokenKind::Float => {
                let max = if negative { 1 << 63 } else { u64::MAX };
                let integer = match kind {
                    TokenKind::Integer => parse_integer(self.input.current_text(), max),
                    _ => None,
                };
                if let Some(value) = integer {
                    self.input.advance();
                    if negative {
                        self.recorder.add_path(location, 5);
                        option.negative_int_value = Some((value as i64).wrapping_neg());
                    } else {
                        self.recorder.add_path(location, 4);
                        option.positive_int_value = Some(value);
                    }
                } else {
                    self.recorder.add_path(location, 6);
                    let value = self.consume_number("Expected number.")?;
                    option.double_value = Some(if negative { -value } else { value });
                }
            }
            TokenKind::String => {
                self.recorder.add_path(location, 7);
                if negative {
                    return self.fail("Invalid '-' symbol before string.");
                }
                option.string_value = Some(self.consume_string("Expected string.")?);
            }
            TokenKind::Symbol if self.looking_at("{") => {
                self.recorder.add_path(location, 8);
                option.aggregate_value = Some(self.parse_uninterpreted_block()?);
            }
            TokenKind::Symbol
            | TokenKind::Start
            | TokenKind::Whitespace
            | TokenKind::Newline
            | TokenKind::UrlChars => return self.fail("Expected option value."),
        }
        Ok(())
    }

    /// Text between braces, with its line breaks and columns kept so that
    /// positions inside it can be mapped back to the file.
    fn parse_uninterpreted_block(&mut self) -> Step<String> {
        self.input.set_report_newlines(true);
        self.input.advance();
        let mut depth = 1;
        let mut value: Vec<u8> = Vec::new();
        while !self.at_end() {
            if self.looking_at("{") {
                depth += 1;
            } else if self.looking_at("}") {
                depth -= 1;
                if depth == 0 {
                    break;
                }
            }
            let current = *self.input.current();
            let previous = *self.input.previous();
            let previous_line = previous.line + i32::from(previous.kind == TokenKind::Newline);
            // Comments are not tokens: fill the space they took.
            if current.line > previous_line {
                value.resize(value.len() + (current.line - previous_line) as usize, b'\n');
                value.resize(value.len() + current.column as usize, b' ');
            } else if current.line == previous_line && current.column > previous.end_column {
                let gap = (current.column - previous.end_column) as usize;
                value.resize(value.len() + gap, b' ');
            }
            value.extend_from_slice(self.input.current_text());
            self.input.advance();
        }
        self.input.set_report_whitespace(false);
        if depth == 0 {
            self.input.advance();
            Ok(lossy(value))
        } else {
            self.fail("Unexpected end of stream while parsing aggregate value.")
        }
    }

    // ------------------------------------------------- ranges and extensions

    /// `start`, `start to end` or `start to max`; the returned end is what the
    /// file says, with `None` for `max`.
    fn parse_range(
        &mut self,
        location: LocationId,
        mut parse_number: impl FnMut(&mut Self, bool) -> Step<i32>,
    ) -> Step<(i32, Option<i32>)> {
        let start_token = *self.input.current();
        let start_location = self.open(location, &[1]);
        let start = parse_number(self, true)?;
        self.close(start_location);
        if !self.try_consume("to") {
            self.token_location(location, &[2], &start_token);
            return Ok((start, Some(start)));
        }
        let end_location = self.open(location, &[2]);
        let end = if self.try_consume("max") {
            None
        } else {
            Some(parse_number(self, false)?)
        };
        self.close(end_location);
        Ok((start, end))
    }

    /// A field number range with an exclusive end.
    fn parse_field_number_range(
        &mut self,
        location: LocationId,
        expected_start: &str,
    ) -> Step<(i32, i32)> {
        let (start, end) = self.parse_range(location, |parser, is_start| {
            let error = if is_start {
                expected_start
            } else {
                "Expected integer."
            };
            let number = parser.consume_int32(error)?;
            if number == i32::MAX {
                return parser.fail("Field number out of bounds.");
            }
            Ok(number)
        })?;
        Ok((start, end.map_or(MAX_RANGE_SENTINEL, |end| end + 1)))
    }

    fn parse_extensions(&mut self, message: &mut DescriptorProto, extensions: LocationId) -> Step {
        self.consume("extensions")?;
        let first = message.extension_range.len();
        loop {
            let location = self.open(extensions, &[message.extension_range.len() as i32]);
            self.record(location, ErrorLocation::Number);
            let (start, end) =
                self.parse_field_number_range(location, "Expected field number range.")?;
            message.extension_range.push(ExtensionRange {
                start: Some(start),
                end: Some(end),
                ..Default::default()
            });
            self.close(location);
            if !self.try_consume(",") {
                break;
            }
        }
        if self.looking_at("[") {
            self.parse_extension_range_options(
                &mut message.extension_range[first..],
                first,
                extensions,
            )?;
        }
        self.consume_end_of_declaration(";", Some(extensions))
    }

    /// Options written once for all ranges of a statement. Every range gets a
    /// copy, and so do their locations.
    fn parse_extension_range_options(
        &mut self,
        ranges: &mut [ExtensionRange],
        first: usize,
        extensions: LocationId,
    ) -> Step {
        let index_component = self.recorder.path(extensions).len();
        let mark = self.recorder.locations.len();
        let location = self.open(extensions, &[first as i32, 3]);
        let mut options = crate::schema::ExtensionRangeOptions::default();
        self.consume("[")?;
        loop {
            self.parse_option(
                &mut options.uninterpreted_option,
                location,
                OptionStyle::Assignment,
            )?;
            if !self.try_consume(",") {
                break;
            }
        }
        self.consume("]")?;
        self.close(location);

        let recorded = self.recorder.locations.split_off(mark);
        for (offset, range) in ranges.iter_mut().enumerate() {
            range.options = Some(options.clone());
            for entry in &recorded {
                let mut entry = entry.clone();
                entry.path[index_component] = (first + offset) as i32;
                self.recorder.locations.push(entry);
            }
        }
        Ok(())
    }

    fn parse_extend(
        &mut self,
        extensions: &mut Vec<FieldDescriptorProto>,
        messages: &mut Vec<DescriptorProto>,
        nested_types: NestedTypes,
        extend: LocationId,
    ) -> Step {
        self.consume("extend")?;
        let extendee_start = *self.input.current();
        let extendee = self.parse_user_defined_type()?;
        let extendee_end = *self.input.previous();
        self.consume_end_of_declaration("{", Some(extend))?;
        let mut is_first = true;
        loop {
            if self.at_end() {
                return self.fail("Reached end of input in extend definition (missing '}').");
            }
            let location = self.open(extend, &[extensions.len() as i32]);
            let extendee_location = self.open(location, &[2]);
            self.recorder.start_at(extendee_location, &extendee_start);
            self.recorder.end_at(extendee_location, &extendee_end);
            if is_first {
                self.record_for(extendee_location, location, ErrorLocation::Extendee);
                is_first = false;
            }
            let mut field = FieldDescriptorProto {
                extendee: Some(extendee.clone()),
                ..Default::default()
            };
            let result = self.parse_message_field(&mut field, messages, nested_types, location);
            extensions.push(field);
            if result.is_err() {
                self.skip_statement();
            }
            self.close(location);
            if self.try_consume_end_of_declaration("}", None) {
                return Ok(());
            }
        }
    }

    // -------------------------------------------------------------- reserved

    /// Reads one `reserved` statement. Names are added to `names`; for numbers
    /// `parse_numbers` is called with the location of the list.
    fn parse_reserved(
        &mut self,
        kind: &ReservedKind,
        names: &mut Vec<String>,
        parent: LocationId,
        parse_numbers: impl FnOnce(&mut Self, LocationId) -> Step,
    ) -> Step {
        let start = *self.input.current();
        self.consume("reserved")?;
        let is_literal = self.looking_at_kind(TokenKind::String);
        let is_name = is_literal || self.looking_at_kind(TokenKind::Identifier);
        if is_literal && self.syntax == Syntax::Editions {
            return self
                .fail("Reserved names must be identifiers in editions, not string literals.");
        }
        if is_name && !is_literal && self.syntax != Syntax::Editions {
            return self.fail(
                "Reserved names must be string literals. (Only editions supports identifiers.)",
            );
        }
        let field = if is_name {
            kind.name_field
        } else {
            kind.range_field
        };
        let location = self.open(parent, &[field]);
        self.recorder.start_at(location, &start);
        if is_name {
            loop {
                let entry = self.open(location, &[names.len() as i32]);
                names.push(if is_literal {
                    self.parse_reserved_literal(kind.expected_literal)?
                } else {
                    self.consume_identifier(kind.expected_identifier)?
                });
                self.close(entry);
                if !self.try_consume(",") {
                    break;
                }
            }
        } else {
            parse_numbers(self, location)?;
        }
        self.consume_end_of_declaration(";", Some(location))?;
        self.close(location);
        Ok(())
    }

    fn parse_reserved_literal(&mut self, expected: &str) -> Step<String> {
        let token = *self.input.current();
        let name = self.consume_string(expected)?;
        let is_valid = is_identifier(&name);
        let name = lossy(name);
        if !is_valid {
            self.input.warning(
                token.line,
                token.column,
                format!("Reserved name \"{name}\" is not a valid identifier."),
            );
        }
        Ok(name)
    }

    fn parse_message_reserved(
        &mut self,
        message: &mut DescriptorProto,
        parent: LocationId,
    ) -> Step {
        let ranges = &mut message.reserved_range;
        self.parse_reserved(
            &MESSAGE_RESERVED,
            &mut message.reserved_name,
            parent,
            |parser, list| {
                let mut expected = "Expected field name or number range.";
                loop {
                    let location = parser.open(list, &[ranges.len() as i32]);
                    parser.record(location, ErrorLocation::Number);
                    let (start, end) = parser.parse_field_number_range(location, expected)?;
                    ranges.push(ReservedRange {
                        start: Some(start),
                        end: Some(end),
                        ..Default::default()
                    });
                    parser.close(location);
                    expected = "Expected field number range.";
                    if !parser.try_consume(",") {
                        return Ok(());
                    }
                }
            },
        )
    }

    fn parse_enum_reserved(&mut self, proto: &mut EnumDescriptorProto, parent: LocationId) -> Step {
        let ranges = &mut proto.reserved_range;
        self.parse_reserved(
            &ENUM_RESERVED,
            &mut proto.reserved_name,
            parent,
            |parser, list| {
                let mut expected = "Expected enum value or number range.";
                loop {
                    let location = parser.open(list, &[ranges.len() as i32]);
                    parser.record(location, ErrorLocation::Number);
                    let (start, end) = parser.parse_range(location, |parser, is_start| {
                        parser.consume_signed_int32(if is_start {
                            expected
                        } else {
                            "Expected integer."
                        })
                    })?;
                    ranges.push(EnumReservedRange {
                        start: Some(start),
                        end: Some(end.unwrap_or(i32::MAX)),
                        ..Default::default()
                    });
                    parser.close(location);
                    expected = "Expected enum number range.";
                    if !parser.try_consume(",") {
                        return Ok(());
                    }
                }
            },
        )
    }

    // ---------------------------------------------------------------- oneofs

    fn parse_oneof(&mut self, message: &mut DescriptorProto, message_location: LocationId) -> Step {
        let index = message.oneof_decl.len();
        let location = self.open(message_location, &[8, index as i32]);
        message.oneof_decl.push(OneofDescriptorProto::default());
        self.consume("oneof")?;
        let name = self.open(location, &[1]);
        message.oneof_decl[index].name = Some(self.consume_identifier("Expected oneof name.")?);
        self.close(name);
        self.consume_end_of_declaration("{", Some(location))?;
        loop {
            if self.at_end() {
                return self.fail("Reached end of input in oneof definition (missing '}').");
            }
            if self.looking_at("option") {
                let options = message.oneof_decl[index]
                    .options
                    .get_or_insert_with(Default::default);
                let options_location = self.open(location, &[2]);
                self.parse_option(
                    &mut options.uninterpreted_option,
                    options_location,
                    OptionStyle::Statement,
                )?;
                self.close(options_location);
            } else {
                self.parse_oneof_field(message, index, message_location);
            }
            if self.try_consume_end_of_declaration("}", None) {
                break;
            }
        }
        self.close(location);
        Ok(())
    }

    fn parse_oneof_field(
        &mut self,
        message: &mut DescriptorProto,
        oneof_index: usize,
        message_location: LocationId,
    ) {
        if ["required", "optional", "repeated"]
            .iter()
            .any(|label| self.looking_at(label))
        {
            self.error("Fields in oneofs must not have labels (required / optional / repeated).");
            // Continue as if the label was not there.
            self.input.advance();
        }
        let location = self.open(message_location, &[2, message.field.len() as i32]);
        let mut field = FieldDescriptorProto {
            label: Some(FieldLabel::Optional),
            oneof_index: Some(oneof_index as i32),
            ..Default::default()
        };
        let result = self.parse_message_field_no_label(
            &mut field,
            &mut message.nested_type,
            NestedTypes {
                parent: message_location,
                field: 3,
            },
            location,
        );
        message.field.push(field);
        if result.is_err() {
            self.skip_statement();
        }
        self.close(location);
    }

    // ----------------------------------------------------------------- enums

    fn parse_enum_definition(
        &mut self,
        enum_type: &mut EnumDescriptorProto,
        visibility: Option<Visibility>,
        location: LocationId,
    ) -> Step {
        self.consume("enum")?;
        let name = self.open(location, &[1]);
        self.record_for(name, location, ErrorLocation::Name);
        enum_type.name = Some(self.consume_identifier("Expected enum name.")?);
        self.close(name);
        self.consume_end_of_declaration("{", Some(location))?;
        while !self.try_consume_end_of_declaration("}", None) {
            if self.at_end() {
                return self.fail("Reached end of input in enum definition (missing '}').");
            }
            if self.parse_enum_statement(enum_type, location).is_err() {
                self.skip_statement();
            }
        }
        self.validate_enum(enum_type)?;
        enum_type.visibility = visibility;
        Ok(())
    }

    fn validate_enum(&mut self, enum_type: &EnumDescriptorProto) -> Step {
        let name = enum_type.name.as_deref().unwrap_or_default();
        let allow_alias = enum_type
            .options
            .iter()
            .flat_map(|options| &options.uninterpreted_option)
            .find(|option| is_plain_option(option, "allow_alias"))
            .map(|option| option.identifier_value.as_deref() == Some("true"));
        match allow_alias {
            Some(false) => self.fail(format!(
                "\"{name}\" declares 'option allow_alias = false;' which has no effect. \
                 Please remove the declaration."
            )),
            Some(true) => {
                let mut numbers = HashSet::new();
                let has_alias = enum_type
                    .value
                    .iter()
                    .any(|value| !numbers.insert(value.number.unwrap_or(0)));
                if has_alias {
                    return Ok(());
                }
                self.fail(format!(
                    "\"{name}\" declares support for enum aliases but no enum values share \
                     field numbers. Please remove the unnecessary 'option allow_alias = true;' \
                     declaration."
                ))
            }
            None => Ok(()),
        }
    }

    fn parse_enum_statement(
        &mut self,
        enum_type: &mut EnumDescriptorProto,
        enum_location: LocationId,
    ) -> Step {
        if self.try_consume_end_of_declaration(";", None) {
            Ok(())
        } else if self.looking_at("option") {
            let options = enum_type.options.get_or_insert_with(Default::default);
            let location = self.open(enum_location, &[3]);
            self.parse_option(
                &mut options.uninterpreted_option,
                location,
                OptionStyle::Statement,
            )?;
            self.close(location);
            Ok(())
        } else if self.looking_at("reserved") {
            self.parse_enum_reserved(enum_type, enum_location)
        } else {
            let location = self.open(enum_location, &[2, enum_type.value.len() as i32]);
            let mut value = EnumValueDescriptorProto::default();
            let result = self.parse_enum_constant(&mut value, location);
            enum_type.value.push(value);
            self.close(location);
            result
        }
    }

    fn parse_enum_constant(
        &mut self,
        value: &mut EnumValueDescriptorProto,
        location: LocationId,
    ) -> Step {
        let name = self.open(location, &[1]);
        self.record_for(name, location, ErrorLocation::Name);
        value.name = Some(self.consume_identifier("Expected enum constant name.")?);
        self.close(name);
        self.consume_or("=", "Missing numeric value for enum constant.")?;
        let number = self.open(location, &[2]);
        self.record_for(number, location, ErrorLocation::Number);
        value.number = Some(self.consume_signed_int32("Expected integer.")?);
        self.close(number);
        if self.looking_at("[") {
            let options_location = self.open(location, &[3]);
            self.consume("[")?;
            let options = value.options.get_or_insert_with(Default::default);
            loop {
                self.parse_option(
                    &mut options.uninterpreted_option,
                    options_location,
                    OptionStyle::Assignment,
                )?;
                if !self.try_consume(",") {
                    break;
                }
            }
            self.consume("]")?;
            self.close(options_location);
        }
        self.consume_end_of_declaration(";", Some(location))
    }

    // -------------------------------------------------------------- services

    fn parse_service_definition(
        &mut self,
        service: &mut ServiceDescriptorProto,
        location: LocationId,
    ) -> Step {
        self.consume("service")?;
        let name = self.open(location, &[1]);
        self.record_for(name, location, ErrorLocation::Name);
        service.name = Some(self.consume_identifier("Expected service name.")?);
        self.close(name);
        self.consume_end_of_declaration("{", Some(location))?;
        while !self.try_consume_end_of_declaration("}", None) {
            if self.at_end() {
                return self.fail("Reached end of input in service definition (missing '}').");
            }
            if self.parse_service_statement(service, location).is_err() {
                self.skip_statement();
            }
        }
        Ok(())
    }

    fn parse_service_statement(
        &mut self,
        service: &mut ServiceDescriptorProto,
        service_location: LocationId,
    ) -> Step {
        if self.try_consume_end_of_declaration(";", None) {
            Ok(())
        } else if self.looking_at("option") {
            let options = service.options.get_or_insert_with(Default::default);
            let location = self.open(service_location, &[3]);
            self.parse_option(
                &mut options.uninterpreted_option,
                location,
                OptionStyle::Statement,
            )?;
            self.close(location);
            Ok(())
        } else {
            let location = self.open(service_location, &[2, service.method.len() as i32]);
            let mut method = MethodDescriptorProto::default();
            let result = self.parse_service_method(&mut method, location);
            service.method.push(method);
            self.close(location);
            result
        }
    }

    fn parse_service_method(
        &mut self,
        method: &mut MethodDescriptorProto,
        location: LocationId,
    ) -> Step {
        self.consume("rpc")?;
        let name = self.open(location, &[1]);
        self.record_for(name, location, ErrorLocation::Name);
        method.name = Some(self.consume_identifier("Expected method name.")?);
        self.close(name);

        let (streaming, input) =
            self.parse_method_type(location, 5, 2, ErrorLocation::InputType)?;
        method.client_streaming = streaming;
        method.input_type = Some(input);
        self.consume("returns")?;
        let (streaming, output) =
            self.parse_method_type(location, 6, 3, ErrorLocation::OutputType)?;
        method.server_streaming = streaming;
        method.output_type = Some(output);

        if !self.looking_at("{") {
            return self.consume_end_of_declaration(";", Some(location));
        }
        self.consume_end_of_declaration("{", Some(location))?;
        let options = method.options.get_or_insert_with(Default::default);
        while !self.try_consume_end_of_declaration("}", None) {
            if self.at_end() {
                return self.fail("Reached end of input in method options (missing '}').");
            }
            if self.try_consume_end_of_declaration(";", None) {
                continue;
            }
            let options_location = self.open(location, &[4]);
            let result = self.parse_option(
                &mut options.uninterpreted_option,
                options_location,
                OptionStyle::Statement,
            );
            if result.is_err() {
                self.skip_statement();
            }
            self.close(options_location);
        }
        Ok(())
    }

    /// `(Type)` or `(stream Type)`.
    fn parse_method_type(
        &mut self,
        method: LocationId,
        streaming_field: i32,
        type_field: i32,
        kind: ErrorLocation,
    ) -> Step<(Option<bool>, String)> {
        self.consume("(")?;
        let mut streaming = None;
        let streaming_location = self.looking_at("stream").then(|| {
            let location = self.open(method, &[streaming_field]);
            self.record_for(location, method, ErrorLocation::Other);
            location
        });
        if let Some(location) = streaming_location {
            streaming = Some(true);
            self.consume("stream")?;
            self.close(location);
        }
        let location = self.open(method, &[type_field]);
        self.record_for(location, method, kind);
        let name = self.parse_user_defined_type()?;
        self.close(location);
        self.consume(")")?;
        Ok((streaming, name))
    }
}

/// Where the messages of groups and maps found in a field go.
#[derive(Clone, Copy)]
struct NestedTypes {
    parent: LocationId,
    /// Field number of the message list in the parent.
    field: i32,
}

/// Replaces the end of `to max` ranges. The limit depends on an option that may
/// come after the range.
fn adjust_max_ranges(message: &mut DescriptorProto) {
    let is_message_set = message
        .options
        .iter()
        .flat_map(|options| &options.uninterpreted_option)
        .any(|option| {
            is_plain_option(option, "message_set_wire_format")
                && option.identifier_value.as_deref() == Some("true")
        });
    let max = if is_message_set {
        i32::MAX
    } else {
        MAX_FIELD_NUMBER + 1
    };
    let extension_ends = message.extension_range.iter_mut().map(|r| &mut r.end);
    let reserved_ends = message.reserved_range.iter_mut().map(|r| &mut r.end);
    for end in extension_ends.chain(reserved_ends) {
        if *end == Some(MAX_RANGE_SENTINEL) {
            *end = Some(max);
        }
    }
}

/// Every proto3 `optional` field is the only member of a oneof made for it.
fn generate_synthetic_oneofs(message: &mut DescriptorProto) {
    let mut names: HashSet<String> = message
        .field
        .iter()
        .filter_map(|field| field.name.clone())
        .chain(message.oneof_decl.iter().filter_map(|o| o.name.clone()))
        .collect();
    for field in &mut message.field {
        if field.proto3_optional != Some(true) {
            continue;
        }
        let mut name = field.name.clone().unwrap_or_default();
        if !name.starts_with('_') {
            name.insert(0, '_');
        }
        while names.contains(&name) {
            name.insert(0, 'X');
        }
        names.insert(name.clone());
        field.oneof_index = Some(message.oneof_decl.len() as i32);
        message.oneof_decl.push(OneofDescriptorProto {
            name: Some(name),
            ..Default::default()
        });
    }
}

/// Turns a map field into a repeated field of a generated entry message.
fn generate_map_entry(map_field: MapField, field: &mut FieldDescriptorProto) -> DescriptorProto {
    let name = map_entry_name(field.name.as_deref().unwrap_or_default());
    field.type_name = Some(name.clone());

    let entry_field = |name: &str, number: i32, type_ref: TypeRef| {
        let mut entry = FieldDescriptorProto {
            name: Some(name.to_string()),
            label: Some(FieldLabel::Optional),
            number: Some(number),
            ..Default::default()
        };
        type_ref.apply_to(&mut entry);
        entry
    };
    let mut fields = vec![
        entry_field("key", 1, map_field.key),
        entry_field("value", 2, map_field.value),
    ];

    // Options that describe the strings and features of the map also apply to
    // the generated fields.
    for option in field.options.iter().flat_map(|o| &o.uninterpreted_option) {
        let is_feature = option.name.first().is_some_and(|part| {
            !part.is_extension && part.name_part.as_deref() == Some("features")
        });
        for entry in &mut fields {
            let is_utf8_option =
                is_plain_option(option, "enforce_utf8") && entry.r#type == Some(FieldType::String);
            if is_feature || is_utf8_option {
                entry
                    .options
                    .get_or_insert_with(Default::default)
                    .uninterpreted_option
                    .push(option.clone());
            }
        }
    }

    DescriptorProto {
        name: Some(name),
        field: fields,
        options: Some(crate::schema::MessageOptions {
            map_entry: Some(true),
            ..Default::default()
        }),
        ..Default::default()
    }
}
