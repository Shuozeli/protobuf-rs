#!/usr/bin/env python3
"""Records what the official protoc does, for compiler/tests/official_test.rs.

Usage: update_official_cases.py PROTOC PROTOBUF_SOURCE

PROTOC is an official release binary, PROTOBUF_SOURCE the source tree of the
same version. Source texts come from the unit tests in that tree. Results go to
testdata/official.
"""

import concurrent.futures
import os
import re
import shutil
import subprocess
import sys
import tempfile

ROOT = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
OUT = os.path.join(ROOT, "testdata", "official")
PROTOS = os.path.join(OUT, "protos")
UNIT_TESTS = [
    "compiler/parser_unittest.cc",
    "compiler/importer_unittest.cc",
    "compiler/command_line_interface_unittest.cc",
    "compiler/retention_unittest.cc",
    "compiler/code_generator_unittest.cc",
    "descriptor_unittest.cc",
    "feature_resolver_test.cc",
    "descriptor_visitor_test.cc",
]
TEXT_TESTS = ["text_format_unittest.cc", "map_test.inc", "any_test.cc"]
TEXT_TYPES = [
    ("proto2_unittest.TestAllTypes", "google/protobuf/unittest.proto"),
    ("proto2_unittest.TestAllExtensions", "google/protobuf/unittest.proto"),
    ("proto2_unittest.TestMap", "google/protobuf/map_unittest.proto"),
    ("proto2_unittest.TestAny", "google/protobuf/any_test.proto"),
    ("proto3_unittest.TestAllTypes", "google/protobuf/unittest_proto3.proto"),
]
ESCAPES = {"n": "\n", "t": "\t", "r": "\r", "a": "\a", "b": "\b", "f": "\f", "v": "\v"}
LOG_PREFIX = re.compile(rb"^[WEF]\d{4} [\d:.]+ +\d+ \S+\] ", re.M)


def unescape(text):
    def replace(match):
        code = match.group(1)
        if code[0] == "x" and len(code) > 1:
            return chr(int(code[1:], 16) & 255)
        if code[0] in "01234567":
            return chr(int(code, 8) & 255)
        return ESCAPES.get(code, code)

    return re.sub(r"\\(x[0-9a-fA-F]+|[0-7]{1,3}|.)", replace, text, flags=re.S)


def literals(path):
    """String literals of a C++ file, adjacent ones joined."""
    with open(path, encoding="utf-8", errors="replace") as file:
        source = re.sub(r"^\s*//.*$", "", file.read(), flags=re.M)
    token = re.compile(
        r'R"(\w*)\((.*?)\)\1"|"((?:[^"\\\n]|\\.)*)"|(\s+)|(//[^\n]*)|(.)', re.S
    )
    joined, found = None, []
    for match in token.finditer(source):
        if match.group(2) is not None:
            joined = (joined or "") + match.group(2)
        elif match.group(3) is not None:
            joined = (joined or "") + unescape(match.group(3))
        elif match.group(4) is None and match.group(5) is None and joined is not None:
            found.append(joined)
            joined = None
    return list(dict.fromkeys(found))


def fnv1a(data):
    value = 0xCBF29CE484222325
    for byte in data:
        value = (value ^ byte) * 0x100000001B3 & 0xFFFFFFFFFFFFFFFF
    return value


class Case:
    """Blocks of bytes with names, in the order of the file."""

    def __init__(self, **inputs):
        self.blocks = [(name, value) for name, value in inputs.items()]

    def add_result(self, code, stderr, output):
        self.blocks.append(("exit", str(code).encode()))
        self.blocks.append(("stderr", LOG_PREFIX.sub(b"", stderr.replace(PROTOS.encode(), b"PROTOS"))))
        text = b"none" if output is None else b"%d %016x" % (len(output), fnv1a(output))
        self.blocks.append(("output", text))

    def write(self, file):
        for name, value in self.blocks:
            file.write(b"%s %d\n%s\n" % (name.encode(), len(value), value))
        file.write(b"\n")


def is_recordable(code, stderr):
    """protoc aborts on some input, and prints bytes that are not UTF-8."""
    try:
        stderr.decode()
    except UnicodeDecodeError:
        return False
    return code in (0, 1)


def run_to_file(protoc, arguments, directory):
    output = os.path.join(directory, "out")
    command = [protoc, *arguments, "-oout"]
    done = subprocess.run(command, cwd=directory, capture_output=True, check=False)
    data = None
    if os.path.exists(output):
        with open(output, "rb") as file:
            data = file.read()
    return done, data


def source_case(protoc, source):
    source = source.encode("utf-8", "surrogateescape")
    with tempfile.TemporaryDirectory() as directory:
        with open(os.path.join(directory, "t.proto"), "wb") as file:
            file.write(source)
        arguments = ["-I.", "-I" + PROTOS, "--include_source_info", "--retain_options", "t.proto"]
        done, data = run_to_file(protoc, arguments, directory)
    if not is_recordable(done.returncode, done.stderr):
        return None
    case = Case(source=source)
    case.add_result(done.returncode, done.stderr, data)
    return case


def descriptor_case(protoc, text):
    if not re.search(r"\bfile\s*\{", text):
        text = "file { " + text + "\n }"
    names = re.findall(r"(?:^|[\s{])name:\s*['\"]([^'\"]*\.proto)['\"]", text)
    if not names:
        return None
    text = text.encode("utf-8", "replace")
    arguments = ["-I" + PROTOS, "--encode=google.protobuf.FileDescriptorSet"]
    command = [protoc, *arguments, "google/protobuf/descriptor.proto"]
    encoded = subprocess.run(command, input=text, capture_output=True, check=False)
    if encoded.returncode != 0 or not encoded.stdout:
        return None
    with tempfile.TemporaryDirectory() as directory:
        with open(os.path.join(directory, "set"), "wb") as file:
            file.write(encoded.stdout)
        arguments = ["--descriptor_set_in=set", "--include_imports", "--retain_options", names[-1]]
        done, data = run_to_file(protoc, arguments, directory)
    if not is_recordable(done.returncode, done.stderr):
        return None
    case = Case(set=text, file=names[-1].encode())
    case.add_result(done.returncode, done.stderr, data)
    return case


def text_case(protoc, item):
    (type_name, file), text = item
    text = text.encode("utf-8", "surrogateescape")
    arguments = ["-I" + PROTOS, "--encode=" + type_name, "--deterministic_output", file]
    done = subprocess.run([protoc, *arguments], input=text, capture_output=True, check=False)
    if not is_recordable(done.returncode, done.stderr):
        return None
    if done.returncode != 0 and type_name != TEXT_TYPES[0][0]:
        # Errors hardly depend on the type.
        return None
    decoded = None
    if done.returncode == 0:
        arguments = ["-I" + PROTOS, "--decode=" + type_name, file]
        command = [protoc, *arguments]
        decoded = subprocess.run(command, input=done.stdout, capture_output=True, check=True)
    case = Case(type=type_name.encode(), file=file.encode(), text=text)
    data = done.stdout if done.returncode == 0 else None
    case.add_result(done.returncode, done.stderr, data)
    if decoded is not None:
        case.blocks.append(("decoded", decoded.stdout))
    return case


def proto_file_case(protoc, name):
    with tempfile.TemporaryDirectory() as directory:
        arguments = ["-I" + PROTOS, "--include_source_info", "--include_imports", name]
        done, data = run_to_file(protoc, arguments, directory)
    if not is_recordable(done.returncode, done.stderr):
        return None
    case = Case(file=name.encode())
    case.add_result(done.returncode, done.stderr, data)
    return case


def write_cases(name, function, protoc, inputs):
    with concurrent.futures.ThreadPoolExecutor() as pool:
        cases = [case for case in pool.map(lambda item: function(protoc, item), inputs) if case]
    with open(os.path.join(OUT, name), "wb") as file:
        for case in cases:
            case.write(file)
    print(f"{name}: {len(cases)} cases")


def copy_protos(source):
    target = os.path.join(PROTOS, "google", "protobuf")
    shutil.rmtree(PROTOS, ignore_errors=True)
    for folder in ["", "compiler"]:
        os.makedirs(os.path.join(target, folder))
        for name in sorted(os.listdir(os.path.join(source, folder))):
            if name.endswith(".proto"):
                shutil.copyfile(os.path.join(source, folder, name), os.path.join(target, folder, name))


def main():
    protoc = os.path.abspath(sys.argv[1])
    source = os.path.join(os.path.abspath(sys.argv[2]), "src", "google", "protobuf")
    copy_protos(source)
    names = []
    for folder, _, files in sorted(os.walk(PROTOS)):
        names += [os.path.relpath(os.path.join(folder, name), PROTOS) for name in sorted(files)]
    write_cases("files.txt", proto_file_case, protoc, names)

    texts = []
    for test in UNIT_TESTS:
        texts += literals(os.path.join(source, test))
    texts = list(dict.fromkeys(text for text in texts if len(text) > 8))
    sources = [text for text in texts if re.search(r"[;{}]", text)]
    plain = [text for text in sources if "syntax" not in text and "edition" not in text]
    sources += ['edition = "2023";\n' + text for text in plain]
    write_cases("sources.txt", source_case, protoc, sources)
    write_cases("descriptor_sets.txt", descriptor_case, protoc, texts)

    texts = []
    for test in TEXT_TESTS:
        texts += literals(os.path.join(source, test))
    items = [(text_type, text) for text in dict.fromkeys(texts) for text_type in TEXT_TYPES]
    write_cases("texts.txt", text_case, protoc, items)


if __name__ == "__main__":
    main()
