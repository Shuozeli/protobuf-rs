//! Reads and writes messages as the requests of the conformance tests ask.

use std::io::{self, Read, Write};
use std::sync::Arc;

use protoc_rs_runtime::json::{self, JsonMessage, ParseOptions, PrintOptions, TypeRegistry};
use protoc_rs_runtime::{decode, encode, EnumValue};

use crate::conformance::{
    self, conformance_request::Payload, conformance_response::Result as Answer, ConformanceRequest,
    TestCategory, WireFormat,
};
use crate::google;
use crate::protobuf_test_messages::{edition_unstable, editions, proto2, proto3};

/// Answers requests.
pub struct Testee {
    registry: Arc<TypeRegistry>,
}

impl Default for Testee {
    fn default() -> Self {
        Self::new()
    }
}

impl Testee {
    pub fn new() -> Self {
        let mut registry = TypeRegistry::default();
        google::protobuf::register_types(&mut registry);
        proto2::register_types(&mut registry);
        proto3::register_types(&mut registry);
        editions::register_types(&mut registry);
        editions::proto2::register_types(&mut registry);
        editions::proto3::register_types(&mut registry);
        edition_unstable::register_types(&mut registry);
        Self {
            registry: Arc::new(registry),
        }
    }

    pub fn answer(&self, request: &ConformanceRequest) -> Answer {
        match request.message_type.as_str() {
            "conformance.FailureSet" => {
                Answer::ProtobufPayload(encode(&conformance::FailureSet::default()))
            }
            "protobuf_test_messages.proto2.TestAllTypesProto2" => {
                self.test::<proto2::TestAllTypesProto2>(request)
            }
            "protobuf_test_messages.proto3.TestAllTypesProto3" => {
                self.test::<proto3::TestAllTypesProto3>(request)
            }
            "protobuf_test_messages.editions.TestAllTypesEdition2023" => {
                self.test::<editions::TestAllTypesEdition2023>(request)
            }
            "protobuf_test_messages.editions.TestAllTypesEdition2026" => {
                self.test::<editions::TestAllTypesEdition2026>(request)
            }
            "protobuf_test_messages.editions.proto2.TestAllTypesProto2" => {
                self.test::<editions::proto2::TestAllTypesProto2>(request)
            }
            "protobuf_test_messages.editions.proto3.TestAllTypesProto3" => {
                self.test::<editions::proto3::TestAllTypesProto3>(request)
            }
            "protobuf_test_messages.edition_unstable.TestAllTypesEditionUnstable" => {
                self.test::<edition_unstable::TestAllTypesEditionUnstable>(request)
            }
            name => Answer::RuntimeError(format!("unknown message type {name}")),
        }
    }

    fn test<M: JsonMessage>(&self, request: &ConformanceRequest) -> Answer {
        let message = match &request.payload {
            Some(Payload::ProtobufPayload(bytes)) => {
                decode::<M>(bytes).map_err(|error| error.to_string())
            }
            Some(Payload::JsonPayload(text)) => {
                let category = EnumValue::from(TestCategory::JsonIgnoreUnknownParsingTest);
                let options = ParseOptions {
                    ignore_unknown_fields: request.test_category == category,
                    registry: self.registry.clone(),
                    ..Default::default()
                };
                json::from_str_with_options(text, &options).map_err(|error| error.to_string())
            }
            _ => return Answer::Skipped("the format of the input is not supported".to_string()),
        };
        let message: M = match message {
            Ok(message) => message,
            Err(error) => return Answer::ParseError(error),
        };
        match request.requested_output_format.known() {
            Some(WireFormat::Protobuf) => Answer::ProtobufPayload(encode(&message)),
            Some(WireFormat::Json) => {
                let options = PrintOptions {
                    registry: self.registry.clone(),
                    ..Default::default()
                };
                match json::to_string_with_options(&message, &options) {
                    Ok(text) => Answer::JsonPayload(text),
                    Err(error) => Answer::SerializeError(error.to_string()),
                }
            }
            _ => Answer::Skipped("the format of the output is not supported".to_string()),
        }
    }
}

/// Reads a message with its length before it. `None` at the end of the input.
pub fn read_message(input: &mut impl Read) -> io::Result<Option<Vec<u8>>> {
    let mut length = [0; 4];
    match input.read_exact(&mut length) {
        Err(error) if error.kind() == io::ErrorKind::UnexpectedEof => return Ok(None),
        result => result?,
    }
    let mut bytes = vec![0; u32::from_le_bytes(length) as usize];
    input.read_exact(&mut bytes)?;
    Ok(Some(bytes))
}

/// Writes a message with its length before it.
pub fn write_message(output: &mut impl Write, bytes: &[u8]) -> io::Result<()> {
    let length = u32::try_from(bytes.len()).map_err(io::Error::other)?;
    output.write_all(&length.to_le_bytes())?;
    output.write_all(bytes)?;
    output.flush()
}
