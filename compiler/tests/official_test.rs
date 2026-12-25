//! Compares this program with recorded results of the official `protoc`.
//!
//! `scripts/update_official_cases.py` writes the records. The version of
//! `protoc` is the one that `--version` prints.

use std::io::Write;
use std::path::{Path, PathBuf};
use std::process::{Command, Output, Stdio};

/// Named blocks of bytes, in the order of the file.
struct Case(Vec<(String, Vec<u8>)>);

impl Case {
    fn get(&self, name: &str) -> &[u8] {
        self.find(name)
            .unwrap_or_else(|| panic!("case has no {name}"))
    }

    fn find(&self, name: &str) -> Option<&[u8]> {
        let block = self.0.iter().find(|(other, _)| other == name);
        block.map(|(_, value)| value.as_slice())
    }

    fn text(&self, name: &str) -> &str {
        std::str::from_utf8(self.get(name)).unwrap()
    }
}

/// What a run did, in the form of the records.
#[derive(Debug, PartialEq)]
struct Outcome {
    exit: String,
    stderr: String,
    output: String,
}

impl Outcome {
    fn recorded(case: &Case) -> Self {
        Self {
            exit: case.text("exit").to_string(),
            stderr: case.text("stderr").to_string(),
            output: case.text("output").to_string(),
        }
    }

    fn of(run: &Output, output: Option<&[u8]>) -> Self {
        Self {
            exit: run
                .status
                .code()
                .map_or("signal".to_string(), |code| code.to_string()),
            stderr: String::from_utf8_lossy(&run.stderr)
                .replace(&official("protos").display().to_string(), "PROTOS"),
            output: output.map_or("none".to_string(), |bytes| {
                format!("{} {:016x}", bytes.len(), fnv1a(bytes))
            }),
        }
    }
}

fn fnv1a(bytes: &[u8]) -> u64 {
    bytes.iter().fold(0xcbf2_9ce4_8422_2325, |hash, byte| {
        (hash ^ u64::from(*byte)).wrapping_mul(0x0100_0000_01b3)
    })
}

fn official(name: &str) -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../testdata/official")
        .join(name)
}

fn proto_path() -> String {
    format!("-I{}", official("protos").display())
}

fn read_cases(name: &str) -> Vec<Case> {
    let bytes = std::fs::read(official(name)).unwrap();
    let mut rest = bytes.as_slice();
    let mut cases = Vec::new();
    let mut blocks = Vec::new();
    while let Some(end) = rest.iter().position(|byte| *byte == b'\n') {
        let header = std::str::from_utf8(&rest[..end]).unwrap();
        rest = &rest[end + 1..];
        let Some((name, length)) = header.split_once(' ') else {
            cases.push(Case(std::mem::take(&mut blocks)));
            continue;
        };
        let length: usize = length.parse().unwrap();
        blocks.push((name.to_string(), rest[..length].to_vec()));
        rest = &rest[length + 1..];
    }
    cases
}

fn run(arguments: &[&str], directory: &Path, input: &[u8]) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_protoc-rs"))
        .args(arguments)
        .current_dir(directory)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    let mut stdin = child.stdin.take().unwrap();
    let input = input.to_vec();
    let writer = std::thread::spawn(move || {
        // The program may end without reading its input.
        let _ = stdin.write_all(&input);
    });
    let output = child.wait_with_output().unwrap();
    writer.join().unwrap();
    output
}

/// Runs the program with `-oout` in a directory with one file.
fn run_to_file(arguments: &[&str], input: (&str, &[u8])) -> Outcome {
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join(input.0), input.1).unwrap();
    let mut arguments = arguments.to_vec();
    arguments.push("-oout");
    let output = run(&arguments, directory.path(), b"");
    let written = std::fs::read(directory.path().join("out")).ok();
    Outcome::of(&output, written.as_deref())
}

/// Checks one case and describes the difference if there is one.
fn check_case(i: usize, case: &Case, outcome: &impl Fn(&Case) -> Outcome) -> Option<String> {
    let (expected, actual) = (Outcome::recorded(case), outcome(case));
    let input = String::from_utf8_lossy(&case.0[0].1);
    (expected != actual)
        .then(|| format!("case {i}:\n{input}\nexpected {expected:#?}\nactual {actual:#?}"))
}

/// Checks all cases of a file and reports the ones that differ.
fn check_cases(name: &str, outcome: impl Fn(&Case) -> Outcome + Sync) {
    let cases = read_cases(name);
    assert!(!cases.is_empty());
    let threads = std::thread::available_parallelism().map_or(1, usize::from);
    let numbered: Vec<(usize, &Case)> = cases.iter().enumerate().collect();
    let different: Vec<String> = std::thread::scope(|scope| {
        let chunks = numbered.chunks(cases.len().div_ceil(threads));
        let workers: Vec<_> = chunks
            .map(|chunk| {
                let outcome = &outcome;
                scope.spawn(move || {
                    let checked = chunk
                        .iter()
                        .filter_map(|(i, case)| check_case(*i, case, outcome));
                    checked.collect::<Vec<_>>()
                })
            })
            .collect();
        workers
            .into_iter()
            .flat_map(|worker| worker.join().unwrap())
            .collect()
    });
    assert!(
        different.is_empty(),
        "{} of {} cases in {name} differ:\n{}",
        different.len(),
        cases.len(),
        different[..different.len().min(5)].join("\n\n")
    );
}

#[test]
fn proto_files_have_the_same_descriptors() {
    check_cases("files.txt", |case| {
        // Arrange
        let path = proto_path();
        let arguments = [
            &path,
            "--include_source_info",
            "--include_imports",
            case.text("file"),
        ];

        // Act
        run_to_file(&arguments, ("unused", b""))
    });
}

#[test]
fn sources_have_the_same_descriptors_and_messages() {
    check_cases("sources.txt", |case| {
        // Arrange
        let path = proto_path();
        let arguments = [
            "-I.",
            &path,
            "--include_source_info",
            "--retain_options",
            "t.proto",
        ];

        // Act
        run_to_file(&arguments, ("t.proto", case.get("source")))
    });
}

#[test]
fn descriptor_sets_have_the_same_result() {
    check_cases("descriptor_sets.txt", |case| {
        // Arrange
        let encode = [
            &proto_path(),
            "--encode=google.protobuf.FileDescriptorSet",
            "google/protobuf/descriptor.proto",
        ];
        let set = run(&encode, Path::new("."), case.get("set")).stdout;
        let arguments = [
            "--descriptor_set_in=set",
            "--include_imports",
            "--retain_options",
            case.text("file"),
        ];

        // Act
        run_to_file(&arguments, ("set", &set))
    });
}

#[test]
fn text_messages_have_the_same_encoding() {
    check_cases("texts.txt", |case| {
        // Arrange
        let encode = format!("--encode={}", case.text("type"));
        let path = proto_path();
        let arguments = [&path, &encode, "--deterministic_output", case.text("file")];

        // Act
        let output = run(&arguments, Path::new("."), case.get("text"));
        let encoded = output.status.success().then_some(output.stdout.as_slice());
        Outcome::of(&output, encoded)
    });
}

#[test]
fn messages_have_the_same_text() {
    // Arrange
    let cases = read_cases("texts.txt");
    let cases = cases
        .iter()
        .filter_map(|case| Some((case, case.find("decoded")?)));

    for (case, expected) in cases {
        let path = proto_path();
        let encode = format!("--encode={}", case.text("type"));
        let encode = [&path, &encode, "--deterministic_output", case.text("file")];
        let encoded = run(&encode, Path::new("."), case.get("text")).stdout;
        let decode = format!("--decode={}", case.text("type"));

        // Act
        let decoded = run(
            &[&path, &decode, case.text("file")],
            Path::new("."),
            &encoded,
        );

        // Assert
        assert_eq!(
            String::from_utf8_lossy(&decoded.stdout),
            String::from_utf8_lossy(expected)
        );
    }
}
