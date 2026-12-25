//! The package needs its own copy of the license, see `docs/releasing.md`.

use std::path::Path;

#[test]
fn license_is_the_same_as_in_the_repository() {
    // Arrange
    let package = Path::new(env!("CARGO_MANIFEST_DIR"));

    // Act
    let copy = std::fs::read_to_string(package.join("LICENSE")).unwrap();
    let original = std::fs::read_to_string(package.join("../LICENSE")).unwrap();

    // Assert
    assert_eq!(copy, original);
}
