<!-- agent-updated: 2026-12-25T20:02:49Z -->
# Releasing

Only the crate `protoc-rs` in `compiler/` is published on crates.io. All other
crates of the workspace have `publish = false`.

1. Set the new version in `compiler/Cargo.toml`.
2. Check the package. CI does this for every change too:

   ```bash
   cargo publish -p protoc-rs --dry-run
   ```

3. Log in with `cargo login`, then publish:

   ```bash
   cargo publish -p protoc-rs
   ```

A published version cannot be replaced, only yanked.

After the first release, change the README from `cargo install --path compiler` to
`cargo install protoc-rs`.

`compiler/LICENSE` is a copy, because the text is a part of the program
(`--notices`) and symbolic links do not work everywhere. A test checks that it is
the same as `LICENSE`.

The crates `protoc-rs-schema`, `-parser`, `-analyzer`, `-generator`, `-codegen`,
`-cpp-generator`, `-csharp-generator`, `-java-generator` and `-kotlin-generator`
0.1.0 on crates.io are parts of an earlier layout. They are yanked and get no
updates.
