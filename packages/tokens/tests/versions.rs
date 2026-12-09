//! A shipped version never changes: each weight table's SHA-256 is pinned here, so editing one fails until someone
//! changes this list too, in a diff reviewers see. A recalibration adds a version (and a line) instead.

use sha2::{Digest, Sha256};

/// Every version's table and its SHA-256, oldest first.
const SHIPPED: &[(&str, &str)] = &[("1", "35ec24030b01cf857fc612c969f4528b6f6c73f044c84925da1ce5bf1932ee67")];

#[test]
fn no_shipped_table_changes() {
    let versions: Vec<&str> = projections_tokens::versions().collect();
    let pinned: Vec<&str> = SHIPPED.iter().map(|(version, _)| *version).collect();
    assert_eq!(versions, pinned, "every version the crate ships is pinned here");
    for ((version, text), (_, digest)) in projections_tokens::VERSIONS.iter().zip(SHIPPED) {
        let actual = format!("{:x}", Sha256::digest(text.as_bytes()));
        assert_eq!(
            &actual, digest,
            "weights/{version}.json changed; a shipped version never changes, so add a new one"
        );
    }
}

#[test]
fn every_version_parses_and_is_named_for_its_file() {
    for version in projections_tokens::versions() {
        assert_eq!(projections_tokens::estimator(version).unwrap().estimator, version);
    }
}
