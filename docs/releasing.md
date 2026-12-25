<!-- agent-updated: 2026-12-25T18:19:29Z -->
# Releasing

The program `protoc-rs` and the 14 crates it consists of are published on
crates.io. All other crates of the workspace have `publish = false`.

1. Set the new version in the root `Cargo.toml`, in `workspace.package` and in
   every entry of `workspace.dependencies`.
2. Check the packages. CI does this for every change too:

   ```bash
   cargo publish --workspace --dry-run
   ```

3. Log in with `cargo login`, then publish. Cargo finds the right order itself:

   ```bash
   cargo publish --workspace
   ```

A published version cannot be deleted or replaced, only yanked.

For the first release, note that crates.io limits how many new crates an account
can publish in a short time. If Cargo stops because of that, wait and publish the
remaining crates with `cargo publish -p NAME`.

After the first release, change the README from `cargo install --path compiler` to
`cargo install protoc-rs`.

`compiler/LICENSE` is a copy, because the text is a part of the program
(`--notices`) and symbolic links do not work everywhere. A test checks that it is
the same as `LICENSE`.
