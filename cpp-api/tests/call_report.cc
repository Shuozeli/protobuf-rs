// Records which tests use protoc-rs. Is linked with the official tests, and
// writes a line for every test to the file `PROTOC_RS_CALL_REPORT`: its name
// and the number of calls in each `ProtocRsArea`.

#include <gtest/gtest.h>

#include <array>
#include <cstdint>
#include <cstdlib>
#include <fstream>

#include "../cpp/protoc_rs.h"

namespace {

using Calls = std::array<uint64_t, PROTOC_RS_AREA_COUNT>;

Calls CurrentCalls() {
  Calls calls;
  for (size_t area = 0; area < calls.size(); ++area) {
    calls[area] = protoc_rs_calls(area);
  }
  return calls;
}

class CallReport : public testing::EmptyTestEventListener {
 public:
  explicit CallReport(const char* path) : file_(path) {}

  void OnTestStart(const testing::TestInfo&) override {
    start_ = CurrentCalls();
  }

  void OnTestEnd(const testing::TestInfo& test) override {
    const Calls end = CurrentCalls();
    file_ << test.test_suite_name() << '.' << test.name();
    for (size_t area = 0; area < end.size(); ++area) {
      file_ << ' ' << end[area] - start_[area];
    }
    file_ << std::endl;
  }

 private:
  std::ofstream file_;
  Calls start_;
};

const bool is_registered = [] {
  const char* path = std::getenv("PROTOC_RS_CALL_REPORT");
  if (path != nullptr) {
    // The list takes ownership.
    testing::UnitTest::GetInstance()->listeners().Append(new CallReport(path));
  }
  return true;
}();

}  // namespace
