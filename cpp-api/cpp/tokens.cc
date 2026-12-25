// `io::Tokenizer`, `compiler::Parser` and `compiler::SourceLocationTable`.

#include <cstdint>
#include <memory>
#include <string>
#include <tuple>
#include <utility>
#include <vector>

#include "absl/log/absl_log.h"
#include "absl/strings/escaping.h"
#include "absl/strings/string_view.h"
#include "convert.h"
#include "google/protobuf/compiler/parser.h"
#include "google/protobuf/descriptor.h"
#include "google/protobuf/descriptor.pb.h"
#include "google/protobuf/io/tokenizer.h"
#include "google/protobuf/io/zero_copy_stream.h"
#include "protoc_rs.h"

namespace protoc_rs {
using ::google::protobuf::io::ErrorCollector;
using ::google::protobuf::io::Tokenizer;

PROTOC_RS_ACCESS(TokenizerState, std::string* Tokenizer::*,
                 Tokenizer::record_target_)
PROTOC_RS_ACCESS(TokenizerCurrent, Tokenizer::Token Tokenizer::*,
                 Tokenizer::current_)
PROTOC_RS_ACCESS(TokenizerPrevious, Tokenizer::Token Tokenizer::*,
                 Tokenizer::previous_)
PROTOC_RS_ACCESS(TokenizerErrors, ErrorCollector* Tokenizer::*,
                 Tokenizer::error_collector_)
PROTOC_RS_ACCESS(TokenizerAllowF, bool Tokenizer::*,
                 Tokenizer::allow_f_after_float_)
PROTOC_RS_ACCESS(TokenizerComments, Tokenizer::CommentStyle Tokenizer::*,
                 Tokenizer::comment_style_)
PROTOC_RS_ACCESS(TokenizerSpace, bool Tokenizer::*,
                 Tokenizer::require_space_after_number_)
PROTOC_RS_ACCESS(TokenizerMultiline, bool Tokenizer::*,
                 Tokenizer::allow_multiline_strings_)

namespace {

// What a `Tokenizer` has in place of its buffer. The header has no member for
// it, so `record_target_` points to it.
struct TokenizerData {
  google::protobuf::io::ZeroCopyInputStream* stream;
  std::string input;
  // Size of the last chunk of the stream, or 0 at its end.
  int chunk_size = 0;
  ProtocRsTokenizer* tokenizer = nullptr;
};

bool ReadMore(void* context, ProtocRsBytes* all) {
  auto* data = static_cast<TokenizerData*>(context);
  const void* chunk = nullptr;
  const bool has_more = data->stream->Next(&chunk, &data->chunk_size);
  if (!has_more) data->chunk_size = 0;
  data->input.append(static_cast<const char*>(chunk), data->chunk_size);
  *all = ToBytes(data->input);
  return has_more;
}

TokenizerData* DataOf(const Tokenizer& tokenizer) {
  return reinterpret_cast<TokenizerData*>(tokenizer.*Get(TokenizerState()));
}

ProtocRsTokenizerOptions OptionsOf(const Tokenizer& tokenizer) {
  ProtocRsTokenizerOptions options;
  options.allow_f_after_float = tokenizer.*Get(TokenizerAllowF());
  options.shell_comments =
      tokenizer.*Get(TokenizerComments()) == Tokenizer::SH_COMMENT_STYLE;
  options.require_space_after_number = tokenizer.*Get(TokenizerSpace());
  options.allow_multiline_strings = tokenizer.*Get(TokenizerMultiline());
  options.report_whitespace = tokenizer.report_whitespace();
  options.report_newlines = tokenizer.report_newlines();
  options.report_url_chars = tokenizer.report_url_chars();
  return options;
}

void UpdateCurrent(Tokenizer& tokenizer) {
  const ProtocRsToken token =
      protoc_rs_tokenizer_current(DataOf(tokenizer)->tokenizer);
  Tokenizer::Token& current = tokenizer.*Get(TokenizerCurrent());
  current.type = static_cast<Tokenizer::TokenType>(token.kind);
  current.text.assign(token.text.data, token.text.size);
  current.line = token.line;
  current.column = token.column;
  current.end_column = token.end_column;
}

bool Next(Tokenizer& tokenizer, const ProtocRsCommentSinks* comments) {
  auto report = [&](const ProtocRsSourceMessage& message) {
    ErrorCollector* collector = tokenizer.*Get(TokenizerErrors());
    collector->RecordError(message.line, message.column, ToView(message.text));
  };
  tokenizer.*Get(TokenizerPrevious()) = tokenizer.current();
  const bool has_token =
      protoc_rs_tokenizer_next(DataOf(tokenizer)->tokenizer,
                               OptionsOf(tokenizer), comments,
                               SourceReporterFor(report));
  UpdateCurrent(tokenizer);
  return has_token;
}

}  // namespace
}  // namespace protoc_rs

namespace google {
namespace protobuf {
namespace io {

ErrorCollector::~ErrorCollector() = default;

Tokenizer::Tokenizer(ZeroCopyInputStream* input,
                     ErrorCollector* error_collector)
    : input_(input),
      error_collector_(error_collector),
      buffer_(nullptr),
      buffer_size_(0),
      buffer_pos_(0),
      read_error_(false),
      line_(0),
      column_(0),
      record_target_(nullptr),
      record_start_(-1),
      allow_f_after_float_(false),
      comment_style_(CPP_COMMENT_STYLE),
      require_space_after_number_(true),
      allow_multiline_strings_(false) {
  auto data = std::make_unique<protoc_rs::TokenizerData>();
  data->stream = input;
  data->tokenizer = protoc_rs_tokenizer_new({data.get(), protoc_rs::ReadMore});
  record_target_ = reinterpret_cast<std::string*>(data.release());
  current_.type = TYPE_START;
  current_.line = 0;
  current_.column = 0;
  current_.end_column = 0;
  previous_ = current_;
}

Tokenizer::~Tokenizer() {
  protoc_rs::TokenizerData* data = protoc_rs::DataOf(*this);
  // Only the last chunk can be given back to the stream.
  const size_t unread = protoc_rs_tokenizer_unread(data->tokenizer);
  if (unread > 0 && unread <= static_cast<size_t>(data->chunk_size)) {
    input_->BackUp(static_cast<int>(unread));
  }
  protoc_rs_tokenizer_free(data->tokenizer);
  delete data;
}

bool Tokenizer::report_whitespace() const { return report_whitespace_; }

void Tokenizer::set_report_whitespace(bool report) {
  report_whitespace_ = report;
  report_newlines_ &= report;
}

bool Tokenizer::report_newlines() const { return report_newlines_; }

void Tokenizer::set_report_newlines(bool report) {
  report_newlines_ = report;
  report_whitespace_ |= report;
}

bool Tokenizer::report_url_chars() const { return report_url_chars_; }

void Tokenizer::set_report_url_chars(bool report) {
  report_url_chars_ = report;
}

bool Tokenizer::Next() { return protoc_rs::Next(*this, nullptr); }

bool Tokenizer::NextWithComments(std::string* prev_trailing_comments,
                                 std::vector<std::string>* detached_comments,
                                 std::string* next_leading_comments) {
  if (detached_comments != nullptr) detached_comments->clear();
  ProtocRsCommentSinks sinks;
  sinks.previous_trailing = prev_trailing_comments == nullptr
                                ? protoc_rs::NullSink()
                                : protoc_rs::SinkFor(prev_trailing_comments);
  sinks.next_leading = next_leading_comments == nullptr
                           ? protoc_rs::NullSink()
                           : protoc_rs::SinkFor(next_leading_comments);
  sinks.detached = protoc_rs::NullSink();
  if (detached_comments != nullptr) {
    sinks.detached = {detached_comments,
                      [](void* context, ProtocRsBytes comment) {
                        static_cast<std::vector<std::string>*>(context)
                            ->emplace_back(comment.data, comment.size);
                      }};
  }
  return protoc_rs::Next(*this, &sinks);
}

bool Tokenizer::ParseInteger(const std::string& text, uint64_t max_value,
                             uint64_t* output) {
  return protoc_rs_parse_integer(protoc_rs::ToBytes(text), max_value, output);
}

double Tokenizer::ParseFloat(const std::string& text) {
  double result = 0;
  if (!TryParseFloat(text, &result)) {
    ABSL_DLOG(FATAL)
        << " Tokenizer::ParseFloat() passed text that could not have been"
           " tokenized as a float: "
        << absl::CEscape(text);
  }
  return result;
}

bool Tokenizer::TryParseFloat(const std::string& text, double* result) {
  return protoc_rs_parse_float(protoc_rs::ToBytes(text), result);
}

void Tokenizer::ParseStringAppend(const std::string& text,
                                  std::string* output) {
  if (text.empty()) {
    ABSL_DLOG(FATAL)
        << " Tokenizer::ParseStringAppend() passed text that could not"
           " have been tokenized as a string: "
        << absl::CEscape(text);
    return;
  }
  std::string value;
  protoc_rs_parse_string(protoc_rs::ToBytes(text), protoc_rs::SinkFor(&value));
  output->append(value);
}

bool Tokenizer::IsIdentifier(absl::string_view text) {
  return protoc_rs_is_identifier(protoc_rs::ToBytes(text));
}

}  // namespace io

namespace compiler {

Parser::Parser()
    : input_(nullptr),
      error_collector_(nullptr),
      source_code_info_(nullptr),
      source_location_table_(nullptr),
      had_errors_(false),
      require_syntax_identifier_(false),
      stop_after_syntax_identifier_(false),
      recursion_depth_(0) {}

Parser::~Parser() = default;

bool Parser::Parse(io::Tokenizer* input, FileDescriptorProto* file) {
  std::vector<std::pair<std::vector<int32_t>, ProtocRsElementPosition>>
      positions;
  std::vector<std::tuple<std::string, int, int>> imports;
  auto add_position = [&](const ProtocRsElementPosition& position) {
    if (position.location == DescriptorPool::ErrorCollector::IMPORT) {
      imports.emplace_back(protoc_rs::ToView(position.import), position.line,
                           position.column);
    } else {
      positions.emplace_back(
          std::vector<int32_t>(position.path,
                               position.path + position.path_size),
          position);
    }
  };
  auto report = [&](const ProtocRsSourceMessage& message) {
    if (error_collector_ == nullptr) return;
    const absl::string_view text = protoc_rs::ToView(message.text);
    if (message.is_warning) {
      error_collector_->RecordWarning(message.line, message.column, text);
    } else {
      error_collector_->RecordError(message.line, message.column, text);
    }
  };
  ProtocRsParserOptions options;
  options.require_syntax = require_syntax_identifier_;
  options.stop_after_syntax = stop_after_syntax_identifier_;
  std::string bytes;
  had_errors_ = !protoc_rs_parse(
      protoc_rs::DataOf(*input)->tokenizer, protoc_rs::OptionsOf(*input),
      options, protoc_rs::SinkFor(&bytes),
      protoc_rs::SinkFor(&syntax_identifier_),
      protoc_rs::PositionReporterFor(add_position),
      protoc_rs::SourceReporterFor(report));
  protoc_rs::UpdateCurrent(*input);
  if (file == nullptr) return !had_errors_;

  FileDescriptorProto parsed;
  (void)parsed.ParsePartialFromString(bytes);
  if (!had_errors_ && !stop_after_syntax_identifier_ && !parsed.has_syntax()) {
    ABSL_LOG(WARNING) << "No edition or syntax specified for the proto file: "
                      << file->name() << ". Please use 'edition = \"YYYY\";' "
                      << " to specify a valid edition "
                      << "version. (Defaulted to \"syntax = \"proto2\";\".)";
  }
  file->MergeFrom(parsed);
  if (source_location_table_ != nullptr) {
    for (const auto& [path, position] : positions) {
      source_location_table_->Add(
          protoc_rs::FindByPath(*file, path),
          static_cast<DescriptorPool::ErrorCollector::ErrorLocation>(
              position.location),
          position.line, position.column);
    }
    for (const auto& [name, line, column] : imports) {
      source_location_table_->AddImport(file, name, line, column);
    }
  }
  return !had_errors_;
}

SourceLocationTable::SourceLocationTable() = default;
SourceLocationTable::~SourceLocationTable() = default;

bool SourceLocationTable::Find(
    const Message* descriptor,
    DescriptorPool::ErrorCollector::ErrorLocation location, int* line,
    int* column) const {
  auto it = location_map_.find({descriptor, location});
  const bool is_found = it != location_map_.end();
  std::tie(*line, *column) = is_found ? it->second : std::make_pair(-1, 0);
  return is_found;
}

bool SourceLocationTable::FindImport(const Message* descriptor,
                                     absl::string_view name, int* line,
                                     int* column) const {
  auto it = import_location_map_.find({descriptor, std::string(name)});
  const bool is_found = it != import_location_map_.end();
  std::tie(*line, *column) = is_found ? it->second : std::make_pair(-1, 0);
  return is_found;
}

void SourceLocationTable::Add(
    const Message* descriptor,
    DescriptorPool::ErrorCollector::ErrorLocation location, int line,
    int column) {
  location_map_[{descriptor, location}] = {line, column};
}

void SourceLocationTable::AddImport(const Message* descriptor,
                                    const std::string& name, int line,
                                    int column) {
  import_location_map_[{descriptor, name}] = {line, column};
}

void SourceLocationTable::Clear() { location_map_.clear(); }

}  // namespace compiler
}  // namespace protobuf
}  // namespace google
