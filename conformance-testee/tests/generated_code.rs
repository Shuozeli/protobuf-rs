//! Behaviour of the generated code that the official tests do not cover.

use std::fmt::Debug;

use protoc_rs_conformance_testee::conformance::{conformance_request::Payload, ConformanceRequest};
use protoc_rs_conformance_testee::protobuf_test_messages::proto2::{
    self, test_all_types_proto2, ForeignMessageProto2, GroupField, TestAllRequiredTypesProto2,
    TestAllRequiredTypesProto2View, TestAllTypesProto2, TestAllTypesProto2View,
};
use protoc_rs_conformance_testee::protobuf_test_messages::proto3::{
    TestAllTypesProto3, TestAllTypesProto3View,
};
use protoc_rs_conformance_testee::testee::read_message;
use protoc_rs_runtime::json::{self, JsonMessage};
use protoc_rs_runtime::view::MessageView;
use protoc_rs_runtime::{
    decode, decode_view, decode_with_options, encode, missing_required_fields, DecodeError,
    DecodeOptions, EnumValue, Message, MessageField,
};

const CASES: &[u8] = include_bytes!("../../testdata/conformance/cases.bin");

/// Payloads of the official tests for a type of message.
fn recorded_payloads(message_type: &str) -> Vec<Vec<u8>> {
    let mut cases = CASES;
    let mut payloads = Vec::new();
    while let Some(request) = read_message(&mut cases).unwrap() {
        read_message(&mut cases).unwrap();
        let request: ConformanceRequest = decode(&request).unwrap();
        if request.message_type != message_type {
            continue;
        }
        if let Some(Payload::ProtobufPayload(bytes)) = request.payload {
            payloads.push(bytes);
        }
    }
    assert!(payloads.len() > 500, "only {} payloads", payloads.len());
    payloads
}

/// Checks that a view reads the same as the message. The debug output has all
/// fields but the unknown ones, which views do not keep.
fn assert_view_is_like_message<'a, M, V>(bytes: &'a [u8])
where
    M: Message + Debug + From<V>,
    V: MessageView<'a>,
{
    let owned = decode::<M>(bytes).map(|message| format!("{message:?}"));
    let view = decode_view::<V>(bytes).map(|view| format!("{:?}", M::from(view)));
    match (owned, view) {
        (Ok(owned), Ok(view)) => assert_eq!(owned, view, "for {bytes:?}"),
        (Err(owned), Err(view)) => assert_eq!(owned, view, "for {bytes:?}"),
        (owned, view) => panic!("message {owned:?} but view {view:?} for {bytes:?}"),
    }
}

#[test]
fn views_read_the_same_as_messages() {
    for bytes in recorded_payloads("protobuf_test_messages.proto3.TestAllTypesProto3") {
        assert_view_is_like_message::<TestAllTypesProto3, TestAllTypesProto3View>(&bytes);
    }
    for bytes in recorded_payloads("protobuf_test_messages.proto2.TestAllTypesProto2") {
        assert_view_is_like_message::<TestAllTypesProto2, TestAllTypesProto2View>(&bytes);
    }
}

/// Damages a message in ways that only depend on `seed`.
fn damaged(bytes: &[u8], seed: usize) -> Vec<u8> {
    let mut bytes = bytes.to_vec();
    let position = seed.wrapping_mul(7919) % bytes.len();
    match seed % 3 {
        0 => bytes.truncate(position),
        1 => bytes[position] ^= 1 << (seed % 8),
        _ => bytes[position] = 0xff,
    }
    bytes
}

fn check_damaged<M: JsonMessage>(payloads: &[Vec<u8>]) {
    let payloads = payloads.iter().filter(|bytes| !bytes.is_empty());
    for bytes in payloads {
        for seed in 0..48 {
            let bytes = damaged(bytes, seed);
            let Ok(message) = decode::<M>(&bytes) else {
                continue;
            };
            let encoded = encode(&message);
            let again: M = decode(&encoded).unwrap();
            assert_eq!(encode(&again), encoded, "for {bytes:?}");
        }
    }
}

#[test]
fn damaged_messages_give_errors_or_stable_messages() {
    let payloads = recorded_payloads("protobuf_test_messages.proto3.TestAllTypesProto3");
    check_damaged::<TestAllTypesProto3>(&payloads);
    let payloads = recorded_payloads("protobuf_test_messages.proto2.TestAllTypesProto2");
    check_damaged::<TestAllTypesProto2>(&payloads);
}

#[test]
fn missing_required_fields_are_an_error() {
    // Arrange: only field 1 is there.
    let bytes = [0x08, 0x01];

    // Act
    let message = decode::<TestAllRequiredTypesProto2>(&bytes);
    let view = decode_view::<TestAllRequiredTypesProto2View>(&bytes);

    // Assert
    let Err(DecodeError::MissingRequiredFields(names)) = message else {
        panic!("{message:?}");
    };
    assert!(names.contains("required_int64"), "{names}");
    assert!(!names.contains("required_int32"), "{names}");
    assert_eq!(view, Err(DecodeError::MissingRequiredFields(names)));
}

#[test]
fn missing_required_fields_have_paths() {
    // Arrange
    let inner = TestAllRequiredTypesProto2::default();
    let message = TestAllRequiredTypesProto2 {
        recursive_message: MessageField::some(inner),
        ..Default::default()
    };

    // Act
    let missing = missing_required_fields(&message);

    // Assert
    assert!(missing.contains(&"required_int32".to_string()));
    assert!(missing.contains(&"recursive_message.required_int32".to_string()));
    assert!(!missing.contains(&"recursive_message".to_string()));
}

#[test]
fn partial_messages_can_be_allowed() {
    // Arrange
    let options = DecodeOptions {
        allow_partial: true,
        ..Default::default()
    };

    // Act
    let message: TestAllRequiredTypesProto2 = decode_with_options(&[0x08, 0x01], &options).unwrap();

    // Assert
    assert_eq!(message.required_int32, Some(1));
    assert_eq!(message.required_int64, None);
}

#[test]
fn defaults_of_the_schema_can_be_read() {
    // Arrange
    let message = TestAllTypesProto2 {
        default_uint32: Some(5),
        ..Default::default()
    };

    // Act and assert
    assert_eq!(message.default_int32, None);
    assert_eq!(message.default_int32_or_default(), -123456789);
    assert_eq!(message.default_uint32_or_default(), 5);
    assert_eq!(message.default_string_or_default(), "Rosebud");
    assert_eq!(message.default_bytes_or_default(), b"joshua");
    assert_eq!(message.default_float_or_default(), 9e9);
}

#[test]
fn extensions_survive_encoding() {
    // Arrange
    let mut message = TestAllTypesProto2::default();
    let group = GroupField {
        group_int32: Some(7),
        ..Default::default()
    };

    // Act
    proto2::EXTENSION_INT32.set(&mut message._unknown_fields, &42);
    proto2::EXTENSION_STRING.set(&mut message._unknown_fields, &"text".to_string());
    proto2::GROUPFIELD.set(&mut message._unknown_fields, &group);
    let read: TestAllTypesProto2 = decode(&encode(&message)).unwrap();

    // Assert
    let fields = &read._unknown_fields;
    assert_eq!(proto2::EXTENSION_INT32.get(fields), Ok(Some(42)));
    assert_eq!(
        proto2::EXTENSION_STRING.get(fields),
        Ok(Some("text".to_string()))
    );
    let read_group = proto2::GROUPFIELD.get(fields).unwrap().unwrap();
    assert_eq!(read_group.group_int32, Some(7));
    assert!(!proto2::EXTENSION_BYTES.is_set(fields));
    assert_eq!(proto2::EXTENSION_BYTES.get(fields), Ok(None));
}

#[test]
fn unknown_values_of_closed_enums_are_unknown_fields() {
    // Arrange: `optional_nested_enum`, field 21, with a number that is not
    // in the schema.
    let bytes = [0xa8, 0x01, 0x63];

    // Act
    let message: TestAllTypesProto2 = decode(&bytes).unwrap();

    // Assert
    assert_eq!(message.optional_nested_enum, None);
    assert_eq!(message._unknown_fields.len(), 1);
    assert_eq!(encode(&message), bytes);
}

#[test]
fn unknown_values_of_open_enums_stay_in_the_field() {
    // Arrange
    let bytes = [0xa8, 0x01, 0x63];

    // Act
    let message: TestAllTypesProto3 = decode(&bytes).unwrap();

    // Assert
    assert_eq!(message.optional_nested_enum, EnumValue::from(99));
    assert_eq!(encode(&message), bytes);
}

/// A message with `depth` messages in it.
fn nested_message(depth: usize) -> Vec<u8> {
    let mut message = TestAllTypesProto2::default();
    for _ in 0..depth {
        message = TestAllTypesProto2 {
            recursive_message: MessageField::some(message),
            ..Default::default()
        };
    }
    encode(&message)
}

#[test]
fn depth_of_messages_is_limited() {
    // Arrange
    let allowed = nested_message(100);
    let too_deep = nested_message(101);

    // Act
    let message = decode::<TestAllTypesProto2>(&allowed);
    let error = decode::<TestAllTypesProto2>(&too_deep);
    let view_error = decode_view::<TestAllTypesProto2View>(&too_deep);

    // Assert
    assert!(message.is_ok());
    assert_eq!(error, Err(DecodeError::RecursionLimitExceeded));
    assert_eq!(view_error, Err(DecodeError::RecursionLimitExceeded));
}

#[test]
fn depth_of_groups_is_limited() {
    // Arrange: an unknown group with many groups in it, field 1000.
    let start = [0xc3, 0x3e];
    let bytes = start.repeat(100_000);

    // Act
    let error = decode::<TestAllTypesProto2>(&bytes);

    // Assert
    assert_eq!(error, Err(DecodeError::RecursionLimitExceeded));
}

#[test]
fn serde_uses_the_json_format_of_protobuf() {
    // Arrange
    let message = TestAllTypesProto2 {
        optional_int64: Some(5),
        optional_bytes: Some(vec![1, 2, 3]),
        optional_foreign_message: MessageField::some(ForeignMessageProto2 {
            c: Some(1),
            ..Default::default()
        }),
        data: MessageField::some(test_all_types_proto2::Data {
            group_int32: Some(3),
            ..Default::default()
        }),
        ..Default::default()
    };

    // Act
    let text = serde_json::to_string(&message).unwrap();
    let read: TestAllTypesProto2 = serde_json::from_str(&text).unwrap();

    // Assert
    assert_eq!(text, json::to_string(&message).unwrap());
    let expected = concat!(
        r#"{"optionalInt64":"5","optionalBytes":"AQID","#,
        r#""optionalForeignMessage":{"c":1},"data":{"groupInt32":3}}"#
    );
    assert_eq!(text, expected);
    assert_eq!(read, message);
}
