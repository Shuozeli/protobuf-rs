//! Messages of `google/protobuf/compiler/plugin.proto`, which compiler and
//! plugins exchange.

use crate::schema::wire::descriptor_message;
use crate::schema::{Edition, FileDescriptorProto, GeneratedCodeInfo};

/// Bits of [`CodeGeneratorResponse::supported_features`].
pub const FEATURE_PROTO3_OPTIONAL: u64 = 1;
pub const FEATURE_SUPPORTS_EDITIONS: u64 = 2;

descriptor_message! {
    "google.protobuf.compiler.Version" => pub struct Version {
        major: optional i32 = 1,
        minor: optional i32 = 2,
        patch: optional i32 = 3,
        suffix: optional String = 4,
    }
}

descriptor_message! {
    "google.protobuf.compiler.CodeGeneratorRequest" => pub struct CodeGeneratorRequest {
        file_to_generate: repeated String = 1,
        parameter: optional String = 2,
        compiler_version: optional Version = 3,
        proto_file: repeated FileDescriptorProto = 15,
        source_file_descriptors: repeated FileDescriptorProto = 17,
    }
}

descriptor_message! {
    "google.protobuf.compiler.CodeGeneratorResponse.File" => pub struct GeneratedFile {
        name: optional String = 1,
        insertion_point: optional String = 2,
        content: optional Vec<u8> = 15,
        generated_code_info: optional GeneratedCodeInfo = 16,
    }
}

descriptor_message! {
    "google.protobuf.compiler.CodeGeneratorResponse" => pub struct CodeGeneratorResponse {
        error: optional String = 1,
        supported_features: optional u64 = 2,
        minimum_edition: optional Edition = 3,
        maximum_edition: optional Edition = 4,
        file: repeated GeneratedFile = 15,
    }
}
