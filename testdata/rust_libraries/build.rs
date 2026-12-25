//! Generates code for three Rust libraries. Each of them runs the program in
//! the environment variable `PROTOC`.

use std::error::Error;
use std::process::Command;

fn main() -> Result<(), Box<dyn Error>> {
    let output = std::env::var("OUT_DIR")?;
    let protoc = std::env::var("PROTOC")?;
    println!("cargo:rerun-if-env-changed=PROTOC");
    println!("cargo:rerun-if-changed={protoc}");
    println!("cargo:rerun-if-changed=proto");
    for library in ["buffa", "prost", "google"] {
        std::fs::create_dir_all(format!("{output}/{library}"))?;
    }
    buffa_build::Config::new()
        .files(&["proto/shop.proto", "proto/parcel.proto"])
        .includes(&["proto"])
        .out_dir(format!("{output}/buffa"))
        .include_file("mod.rs")
        .compile()?;
    prost_build::Config::new()
        .out_dir(format!("{output}/prost"))
        .include_file("mod.rs")
        .compile_protos(&["proto/shop.proto"], &["proto"])?;
    let status = Command::new(protoc)
        .arg("-Iproto")
        .arg(format!("--rust_out={output}/google"))
        .arg("--rust_opt=experimental-codegen=enabled,kernel=upb")
        .arg("proto/parcel.proto")
        .status()?;
    if !status.success() {
        return Err("--rust_out failed".into());
    }
    Ok(())
}
