#!/usr/bin/env python3
"""Compares protoc-rs with the official protoc on many .proto files.

    compare_with_protoc.py PROTOC PROTOC_RS DIRECTORY [--out FLAG[=PARAMETERS]]... [--every N]

DIRECTORY holds one directory per project. For every .proto file both programs
get the same command line; the import paths are guessed from the imports in the
project. Exit code, messages and the bytes of all written files must be the same.

By default the programs write a descriptor set with source info, imports and
source-retention options. With --out they generate code instead, for example
`--out cpp_out --out java_out=lite`.

The exit code is 1 if there is a difference. Files on which the official
program crashes or hangs are only counted.
"""

import argparse
import collections
import concurrent.futures
import os
import re
import subprocess
import sys
import tempfile

IMPORT = re.compile(rb'^\s*import\s+(?:public\s+|weak\s+|option\s+)?"([^"]+)"', re.M)
LOG_PREFIX = re.compile(rb"^[WEF]\d{4} [\d:.]+ +\d+ \S+\] ", re.M)
# The official program also prints how it understood the options, with random
# spaces in it.
OPTION_ERROR = b"Some options could not be correctly parsed"
UNUSED_IMPORT = b" is unused."
TIMEOUT_SECONDS = 120
MAX_FILES_SEARCHED = 60


def proto_files(directory):
    for parent, _, names in os.walk(directory):
        for name in sorted(names):
            path = os.path.join(parent, name)
            if name.endswith(".proto") and not os.path.islink(path):
                yield path


class Project:
    """Finds import paths for the files of a project."""

    def __init__(self, directory):
        self.directory = directory
        self.files = sorted(proto_files(directory))
        self.by_name = collections.defaultdict(list)
        self.imports = {}
        for path in self.files:
            self.by_name[os.path.basename(path)].append(path)
            with open(path, "rb") as file:
                names = IMPORT.findall(file.read())
            self.imports[path] = [name.decode("utf-8", "replace") for name in names]

    def find_import(self, name, importer):
        """The import path and file that are closest to the importing file."""
        candidates = self.by_name.get(os.path.basename(name), [])
        roots = [path[: -len(name) - 1] for path in candidates if path.endswith("/" + name)]
        roots = [root for root in roots if len(root) >= len(self.directory)]
        if not roots:
            return None
        return max(roots, key=lambda root: len(os.path.commonprefix([root + "/", importer])))

    def import_paths(self, path):
        counts = collections.Counter()
        visited = set()
        queue = collections.deque([path])
        while queue and len(visited) < MAX_FILES_SEARCHED:
            current = queue.popleft()
            if current in visited:
                continue
            visited.add(current)
            for name in self.imports[current]:
                root = self.find_import(name, current)
                if root is not None:
                    counts[root] += 1
                    queue.append(os.path.join(root, name))
        roots = [root for root, _ in counts.most_common(8)]
        own = [root for root in roots if path.startswith(root + "/")]
        first = own or [os.path.dirname(path)]
        return list(dict.fromkeys(first + roots + [self.directory]))


def normalized_messages(stderr, replacements):
    for old, new in replacements:
        stderr = stderr.replace(old.encode(), new)
    lines = LOG_PREFIX.sub(b"", stderr).split(b"\n")
    if any(OPTION_ERROR in line for line in lines):
        return OPTION_ERROR
    # The official program prints these warnings in random order.
    unused = iter(sorted(line for line in lines if line.endswith(UNUSED_IMPORT)))
    return b"\n".join(next(unused) if line.endswith(UNUSED_IMPORT) else line for line in lines)


def written_files(directory):
    files = {}
    for parent, _, names in os.walk(directory):
        for name in names:
            path = os.path.join(parent, name)
            with open(path, "rb") as file:
                files[os.path.relpath(path, directory)] = file.read()
    return files


def run(program, path, import_paths, out):
    """Returns exit code, messages and written files, or None after a crash."""
    with tempfile.TemporaryDirectory() as directory:
        command = [program, *("-I" + root for root in import_paths)]
        if out is None:
            command += ["-o" + os.path.join(directory, "set.pb")]
            command += ["--include_source_info", "--include_imports", "--retain_options"]
        else:
            flag, _, parameters = out.partition("=")
            prefix = parameters + ":" if parameters else ""
            command += [f"--{flag}={prefix}{directory}"]
        try:
            done = subprocess.run([*command, path], capture_output=True, timeout=TIMEOUT_SECONDS)
        except subprocess.TimeoutExpired:
            return None
        if done.returncode < 0:
            return None
        replacements = [(program, b"PROGRAM"), (directory, b"OUT")]
        messages = normalized_messages(done.stderr, replacements)
        return done.returncode, messages, written_files(directory)


def compare(official, ours):
    if official is None:
        return "official program crashed"
    if ours is None:
        return "only protoc-rs crashed"
    if official == ours:
        return "same output" if official[0] == 0 else "same error"
    if (official[0] == 0) != (ours[0] == 0):
        return "only protoc-rs failed" if official[0] == 0 else "only protoc failed"
    return "different messages" if official[1] != ours[1] else "different files"


def main():
    parser = argparse.ArgumentParser(description=__doc__.split("\n")[0])
    parser.add_argument("protoc")
    parser.add_argument("protoc_rs")
    parser.add_argument("directory")
    parser.add_argument("--out", action="append", metavar="FLAG[=PARAMETERS]")
    parser.add_argument("--every", type=int, default=1, help="only check every Nth file")
    arguments = parser.parse_args()

    directory = os.path.abspath(arguments.directory)
    jobs = []
    for name in sorted(os.listdir(directory)):
        if os.path.isdir(os.path.join(directory, name)):
            project = Project(os.path.join(directory, name))
            jobs += [(path, project.import_paths(path)) for path in project.files]
    jobs = jobs[:: arguments.every]

    found_difference = False
    for out in arguments.out or [None]:

        def check(job):
            path, import_paths = job
            programs = (arguments.protoc, arguments.protoc_rs)
            return path, compare(*(run(program, path, import_paths, out) for program in programs))

        counts = collections.Counter()
        with concurrent.futures.ThreadPoolExecutor() as executor:
            for path, result in executor.map(check, jobs):
                counts[result] += 1
                if result not in ("same output", "same error", "official program crashed"):
                    found_difference = True
                    print(f"{result}: {os.path.relpath(path, directory)}")
        summary = ", ".join(f"{count} {result}" for result, count in counts.most_common())
        print(f"{out or 'descriptor sets'}: {len(jobs)} files: {summary}")
    return 1 if found_difference else 0


if __name__ == "__main__":
    sys.exit(main())
