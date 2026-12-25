// The C interface of the crate `protoc-rs-cpp-api`. The types are the same as
// in `src/ffi.rs` and in the modules that use them.

#ifndef PROTOC_RS_CPP_API_PROTOC_RS_H_
#define PROTOC_RS_CPP_API_PROTOC_RS_H_

#include <cstddef>
#include <cstdint>

extern "C" {

struct ProtocRsBytes {
  const char* data;
  size_t size;
};

struct ProtocRsSink {
  void* context;
  void (*write)(void* context, ProtocRsBytes bytes);
};

struct ProtocRsSourceMessage {
  ProtocRsBytes file;
  ProtocRsBytes text;
  int32_t line;
  int32_t column;
  bool is_warning;
};

struct ProtocRsSourceReporter {
  void* context;
  void (*report)(void* context, const ProtocRsSourceMessage* message);
};

struct ProtocRsElementPosition {
  const int32_t* path;
  size_t path_size;
  int32_t location;
  ProtocRsBytes import;
  int32_t line;
  int32_t column;
};

struct ProtocRsPositionReporter {
  void* context;
  void (*report)(void* context, const ProtocRsElementPosition* position);
};

struct ProtocRsElementMessage {
  ProtocRsBytes file;
  ProtocRsBytes element;
  const int32_t* path;
  size_t path_size;
  int32_t location;
  bool is_warning;
  ProtocRsBytes text;
};

struct ProtocRsElementReporter {
  void* context;
  void (*report)(void* context, const ProtocRsElementMessage* message);
};

enum ProtocRsArea {
  PROTOC_RS_TOKENIZER,
  PROTOC_RS_PARSER,
  PROTOC_RS_DESCRIPTOR_POOL,
  PROTOC_RS_IMPORTER,
  PROTOC_RS_SOURCE_TREE,
  PROTOC_RS_COMMAND_LINE,
  PROTOC_RS_GENERATOR,
  PROTOC_RS_RETENTION,
  PROTOC_RS_FEATURES,
  // Files that only the official descriptor pool checks.
  PROTOC_RS_OFFICIAL_POOL,
  PROTOC_RS_AREA_COUNT,
};

uint64_t protoc_rs_calls(size_t area);
void protoc_rs_count_official_pool();

// Tokenizer and parser.

struct ProtocRsTokenizer;

struct ProtocRsTokenizerOptions {
  bool allow_f_after_float;
  bool shell_comments;
  bool require_space_after_number;
  bool allow_multiline_strings;
  bool report_whitespace;
  bool report_newlines;
  bool report_url_chars;
};

struct ProtocRsToken {
  int32_t kind;
  ProtocRsBytes text;
  int32_t line;
  int32_t column;
  int32_t end_column;
};

struct ProtocRsCommentSinks {
  ProtocRsSink previous_trailing;
  ProtocRsSink detached;
  ProtocRsSink next_leading;
};

struct ProtocRsParserOptions {
  bool require_syntax;
  bool stop_after_syntax;
};

struct ProtocRsInput {
  void* context;
  bool (*read_more)(void* context, ProtocRsBytes* all);
};

ProtocRsTokenizer* protoc_rs_tokenizer_new(ProtocRsInput input);
void protoc_rs_tokenizer_free(ProtocRsTokenizer* tokenizer);
bool protoc_rs_tokenizer_next(ProtocRsTokenizer* tokenizer,
                              ProtocRsTokenizerOptions options,
                              const ProtocRsCommentSinks* comments,
                              ProtocRsSourceReporter reporter);
ProtocRsToken protoc_rs_tokenizer_current(const ProtocRsTokenizer* tokenizer);
size_t protoc_rs_tokenizer_unread(const ProtocRsTokenizer* tokenizer);
bool protoc_rs_is_identifier(ProtocRsBytes text);
bool protoc_rs_parse_integer(ProtocRsBytes text, uint64_t max,
                             uint64_t* output);
bool protoc_rs_parse_float(ProtocRsBytes text, double* output);
void protoc_rs_parse_string(ProtocRsBytes text, ProtocRsSink output);
bool protoc_rs_parse(ProtocRsTokenizer* tokenizer,
                     ProtocRsTokenizerOptions tokenizer_options,
                     ProtocRsParserOptions options, ProtocRsSink file,
                     ProtocRsSink syntax, ProtocRsPositionReporter positions,
                     ProtocRsSourceReporter reporter);

// Descriptor pools and importers.

struct ProtocRsDirectInput {
  ProtocRsBytes name;
  bool unused_import_is_error;
};

struct ProtocRsPoolSettings {
  ProtocRsBytes feature_defaults;
  const ProtocRsDirectInput* direct_inputs;
  size_t direct_input_count;
  // An `ExtDeclEnforcementLevel`.
  uint8_t extension_declarations;
  bool enforce_naming_style;
  bool enforce_limits;
  bool enforce_visibility;
  bool check_feature_support;
};

bool protoc_rs_pool_check_file(ProtocRsBytes pool_files, ProtocRsBytes file,
                               ProtocRsPoolSettings settings,
                               ProtocRsElementReporter reporter);

struct ProtocRsImporter;

struct ProtocRsSourceTree {
  void* context;
  bool (*read)(void* context, ProtocRsBytes name, ProtocRsSink result);
};

ProtocRsImporter* protoc_rs_importer_new();
void protoc_rs_importer_free(ProtocRsImporter* importer);
bool protoc_rs_importer_import(ProtocRsImporter* importer, ProtocRsBytes name,
                               ProtocRsSourceTree tree,
                               ProtocRsPoolSettings settings,
                               ProtocRsSourceReporter reporter);

struct ProtocRsMapping {
  ProtocRsBytes virtual_path;
  ProtocRsBytes disk_path;
};

bool protoc_rs_disk_file(const ProtocRsMapping* mappings, size_t mapping_count,
                         ProtocRsBytes name, ProtocRsSink result);
int32_t protoc_rs_virtual_file(const ProtocRsMapping* mappings,
                               size_t mapping_count, ProtocRsBytes disk_file,
                               ProtocRsSink name, ProtocRsSink shadowing_file);

// The command line and code generators.

struct ProtocRsProgram;

struct ProtocRsGenerator {
  ProtocRsBytes flag;
  ProtocRsBytes option_flag;
  ProtocRsBytes help;
  uint64_t supported_features;
  int32_t minimum_edition;
  int32_t maximum_edition;
  ProtocRsBytes feature_files;
  const ProtocRsBytes* feature_names;
  size_t feature_count;
  void* context;
  bool (*generate)(void* context, ProtocRsBytes request, ProtocRsSink result);
};

ProtocRsProgram* protoc_rs_program_new();
void protoc_rs_program_free(ProtocRsProgram* program);
void protoc_rs_program_add_generator(ProtocRsProgram* program,
                                     ProtocRsGenerator generator);
void protoc_rs_program_allow_plugins(ProtocRsProgram* program,
                                     ProtocRsBytes prefix);
void protoc_rs_program_set_version_info(ProtocRsProgram* program,
                                        ProtocRsBytes text);
int32_t protoc_rs_program_run(const ProtocRsProgram* program,
                              const ProtocRsBytes* arguments,
                              size_t argument_count);
bool protoc_rs_generate(ProtocRsBytes flag, ProtocRsBytes request,
                        ProtocRsSink result);

// Options and features.

void protoc_rs_strip_options(ProtocRsBytes pool_files, ProtocRsBytes file,
                             ProtocRsSink result);
bool protoc_rs_compile_feature_defaults(ProtocRsBytes pool_files,
                                        const ProtocRsBytes* extensions,
                                        size_t extension_count,
                                        int32_t minimum_edition,
                                        int32_t maximum_edition,
                                        ProtocRsSink result);
bool protoc_rs_resolver_features(ProtocRsBytes defaults, int32_t edition,
                                 ProtocRsSink result);

bool protoc_rs_edition_features(ProtocRsBytes defaults, int32_t edition,
                                ProtocRsSink result);
bool protoc_rs_merge_features(ProtocRsBytes parent, ProtocRsBytes child,
                              ProtocRsSink result);
void protoc_rs_check_lifetimes(ProtocRsBytes pool_files,
                               ProtocRsBytes type_name, ProtocRsBytes message,
                               int32_t edition,
                               ProtocRsSourceReporter reporter);
bool protoc_rs_check_feature_support(ProtocRsBytes support, ProtocRsBytes name,
                                     ProtocRsSink error);
bool protoc_rs_check_field_support(ProtocRsBytes pool_files,
                                   ProtocRsBytes name, ProtocRsSink error);
}

#endif  // PROTOC_RS_CPP_API_PROTOC_RS_H_
