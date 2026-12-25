use crate::analyzer::FileResolver;

macro_rules! embedded_files {
    ($($name:literal,)*) => {
        &[$(($name, include_str!(concat!("well_known_protos/", $name))),)*]
    };
}

/// Files that are part of a `protoc` installation, embedded at compile time.
static EMBEDDED_FILES: &[(&str, &str)] = embedded_files![
    "google/protobuf/any.proto",
    "google/protobuf/api.proto",
    "google/protobuf/c_sharp_features.proto",
    "google/protobuf/compiler/plugin.proto",
    "google/protobuf/cpp_features.proto",
    "google/protobuf/cpp_file_options.proto",
    "google/protobuf/cpp_options.proto",
    "google/protobuf/descriptor.proto",
    "google/protobuf/duration.proto",
    "google/protobuf/empty.proto",
    "google/protobuf/field_mask.proto",
    "google/protobuf/go_features.proto",
    "google/protobuf/java_features.proto",
    "google/protobuf/json_enumvalue_options.proto",
    "google/protobuf/json_options.proto",
    "google/protobuf/source_context.proto",
    "google/protobuf/struct.proto",
    "google/protobuf/timestamp.proto",
    "google/protobuf/type.proto",
    "google/protobuf/wrappers.proto",
    "google/rpc/error_details.proto",
    "google/rpc/status.proto",
];

pub(crate) fn source(name: &str) -> Option<&'static str> {
    let mut files = EMBEDDED_FILES.iter();
    files
        .find(|(known, _)| *known == name)
        .map(|(_, source)| *source)
}

/// Finds the files that come with `protoc`.
pub struct WellKnownResolver;

impl FileResolver for WellKnownResolver {
    fn resolve(&self, name: &str) -> Option<String> {
        source(name).map(str::to_string)
    }
}

/// Finds files with another resolver first, then those that come with
/// `protoc`.
pub struct CombinedResolver<'a> {
    user: &'a dyn FileResolver,
}

impl<'a> CombinedResolver<'a> {
    pub fn new(user: &'a dyn FileResolver) -> Self {
        Self { user }
    }
}

impl FileResolver for CombinedResolver<'_> {
    fn resolve(&self, name: &str) -> Option<String> {
        self.user
            .resolve(name)
            .or_else(|| WellKnownResolver.resolve(name))
    }

    fn read(&self, name: &str) -> Result<Vec<u8>, String> {
        self.user.read(name).or_else(|error| match source(name) {
            Some(text) => Ok(text.as_bytes().to_vec()),
            None => Err(error),
        })
    }
}
