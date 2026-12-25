#!/usr/bin/env python3
"""Runs the official C++ tests of protobuf with protoc-rs in place of the C++ code.

    run_upstream.py SOURCE BUILD OUTPUT

SOURCE is a checkout of protobuf 37.1, and BUILD a directory in which its CMake
target `tests` was built with Ninja, see docs/cpp-api.md. OUTPUT gets the new
libraries, the test program and the results.

The program `tests` runs twice: as it was built, and linked with protoc-rs. Every
test must have the same result in both. The exit code is 1 if there is a
difference or a test fails.
"""

import argparse
import collections
import concurrent.futures
import json
import os
import pathlib
import re
import subprocess
import sys
import tempfile

REPOSITORY = pathlib.Path(__file__).resolve().parents[2]
# As `ProtocRsArea` in cpp/protoc_rs.h.
AREAS = (
    "tokenizer",
    "parser",
    "descriptor pool",
    "importer",
    "source tree",
    "command line",
    "code generators",
    "source retention",
    "features",
    "official descriptor pool only",
)


def run(command, **options):
    return subprocess.run(command, check=True, **options)


def build_library():
    """Returns the path of the static library with the Rust code."""
    command = ["cargo", "build", "--release", "--package", "protoc-rs-cpp-api"]
    messages = run(
        command + ["--message-format=json"],
        cwd=REPOSITORY,
        stdout=subprocess.PIPE,
        text=True,
    ).stdout
    for line in messages.splitlines():
        for name in json.loads(line).get("filenames", ()):
            if name.endswith("libprotoc_rs_cpp_api.a"):
                return name
    sys.exit("cargo did not build the library")


def link_tests(source, build, output):
    """Links the objects of the official tests with the new libraries."""
    crate = REPOSITORY / "cpp-api"
    run([crate / "replace_official.sh", build, source, build_library(), output])
    report = output / "call_report.o"
    google_test = build / "_deps/googletest-src/googletest/include"
    cache = (build / "CMakeCache.txt").read_text()
    local = re.search(r"^FETCHCONTENT_SOURCE_DIR_GOOGLETEST:PATH=(.+)$", cache, re.M)
    if local:
        google_test = pathlib.Path(local[1]) / "googletest/include"
    compiler = os.environ.get("CXX", "c++")
    call_report = crate / "tests/call_report.cc"
    run([compiler, "-std=c++17", "-isystem", google_test, "-c", call_report, "-o", report])

    commands = run(
        ["ninja", "-t", "commands", "tests"], cwd=build, stdout=subprocess.PIPE, text=True
    ).stdout
    link = commands.splitlines()[-1]
    names = ("libprotobuf.a", "libprotoc.a", "libprotoc_rs_cpp_api.a")
    libraries = " ".join(str(output / name) for name in names)
    group = f"-Wl,--start-group {libraries} -Wl,--end-group {report} -o {output}/tests"
    link = re.sub(r" (libprotobuf|libprotoc)\.a(?= |$)", "", link)
    link, count = re.subn(r"-o tests(?= |$)", lambda _: group, link)
    if count != 1:
        sys.exit("cannot find the output file in the command that links the tests")
    run(link, shell=True, cwd=build)
    return output / "tests"


def run_tests(program, source, output, name):
    """Returns the results of a test program by test name."""
    results = output / f"{name}.json"
    results.unlink(missing_ok=True)
    with tempfile.TemporaryDirectory() as directory, open(output / f"{name}.log", "wb") as log:
        environment = dict(
            os.environ,
            TEST_TMPDIR=directory,
            PROTOC_RS_CALL_REPORT=str(output / f"{name}.calls"),
        )
        command = [program, f"--gtest_output=json:{results}"]
        subprocess.run(command, cwd=source, env=environment, stdout=log, stderr=log)
    if not results.exists():
        sys.exit(f"{program} did not finish, see {output / name}.log")
    tests = collections.defaultdict(list)
    for suite in json.loads(results.read_text())["testsuites"]:
        for test in suite["testsuite"]:
            result = "FAILED" if test.get("failures") else test["result"]
            tests[f"{suite['name']}.{test['name']}"].append(result)
    return tests


def print_calls(path):
    calls = [line.split()[1:] for line in path.read_text().splitlines()]
    calls = [[int(count) for count in counts] for counts in calls]
    # The last area is not a part of the library.
    users = sum(any(counts[:-1]) for counts in calls)
    print(f"{users} of {len(calls)} tests use protoc-rs:")
    for area, name in enumerate(AREAS):
        print(f"  {sum(counts[area] > 0 for counts in calls):5} {name}")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("source", type=pathlib.Path)
    parser.add_argument("build", type=pathlib.Path)
    parser.add_argument("output", type=pathlib.Path)
    arguments = parser.parse_args()
    source, build = arguments.source.resolve(), arguments.build.resolve()
    output = arguments.output.resolve()
    output.mkdir(parents=True, exist_ok=True)

    program = link_tests(source, build, output)
    with concurrent.futures.ThreadPoolExecutor() as executor:
        official = executor.submit(run_tests, build / "tests", source, output, "official")
        ours = executor.submit(run_tests, program, source, output, "protoc-rs")
    official, ours = official.result(), ours.result()

    is_ok = True
    for name in sorted(official.keys() | ours.keys()):
        expected, actual = official.get(name), ours.get(name)
        if expected != actual or "FAILED" in actual:
            is_ok = False
            print(f"{name}: {expected} with the official library, {actual} with protoc-rs")
    for name, tests in (("official library", official), ("protoc-rs", ours)):
        counts = collections.Counter(result for results in tests.values() for result in results)
        print(f"{name}: " + ", ".join(f"{n} {r.lower()}" for r, n in sorted(counts.items())))
    print_calls(output / "protoc-rs.calls")
    return 0 if is_ok else 1


if __name__ == "__main__":
    sys.exit(main())
