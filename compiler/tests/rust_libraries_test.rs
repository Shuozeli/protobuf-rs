//! Uses this program in place of `protoc` for the Rust libraries `buffa`,
//! `prost` and `google-protobuf`.

use std::path::Path;
use std::process::Command;

#[test]
fn rust_libraries_work_with_this_program() {
    // Arrange
    let project = Path::new(env!("CARGO_MANIFEST_DIR")).join("../testdata/rust_libraries");
    let target = Path::new(env!("CARGO_TARGET_TMPDIR")).join("rust_libraries");

    // Act
    let output = Command::new(env!("CARGO"))
        .arg("run")
        .current_dir(project)
        .env("PROTOC", env!("CARGO_BIN_EXE_protoc-rs"))
        .env("CARGO_TARGET_DIR", target)
        .output()
        .unwrap();

    // Assert
    let errors = String::from_utf8_lossy(&output.stderr);
    assert!(output.status.success(), "{errors}");
}
