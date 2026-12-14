//! Reading a saved extraction's `provenance.revision` into the typed
//! [`crate::revision`] model and checking it: the `validate-revision`
//! operation's boundary.

use super::fields::{choice, fields, text};
use crate::revision::{Kind, Revision, check};
use crate::{Failure, fail, pointer};
use serde_json::{Value, json};

/// The lengths of a Git object ID: SHA-1, then SHA-256, in hexadecimal digits.
const OBJECT_ID_LENGTHS: [usize; 2] = [40, 64];

/// A full Git object ID in lowercase hexadecimal, never abbreviated.
fn object_id(value: &str) -> bool {
    OBJECT_ID_LENGTHS.contains(&value.len()) && value.bytes().all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
}

/// Reads and checks a saved extraction's revision at `path`
/// ([`crate::revision::check`]), and returns it as saved. Fails at the field
/// that is malformed, or at the one that disagrees with the others.
pub fn revision(value: &Value, path: &str) -> Result<Value, Failure> {
    fields(value, &["kind", "ref", "commit", "dirty"], path)?;
    let kind = choice(
        &value["kind"],
        &Kind::ALL,
        Kind::name,
        &pointer(path, "kind"),
        "Expected `commit` or `working-tree`",
    )?;
    let commit_path = pointer(path, "commit");
    let commit = text(&value["commit"], &commit_path, false)?;
    if !object_id(commit) {
        return Err(fail(
            "invalid-commit",
            &commit_path,
            "Expected an immutable Git commit: 40 or 64 lowercase hexadecimal digits",
        ));
    }
    let dirty = value["dirty"]
        .as_bool()
        .ok_or_else(|| fail("invalid-type", &pointer(path, "dirty"), "Expected a boolean"))?;
    let reference = text(&value["ref"], &pointer(path, "ref"), true)?;
    let revision = Revision {
        kind,
        reference: reference.to_owned(),
        commit: commit.to_owned(),
        dirty,
    };
    check(&revision).map_err(|violation| fail("invalid-revision", &pointer(path, violation.field()), violation.message()))?;
    Ok(json!({"kind": kind.name(), "ref": reference, "commit": commit, "dirty": dirty}))
}

#[cfg(test)]
mod tests {
    use super::*;

    const COMMIT: &str = "0123456789abcdef0123456789abcdef01234567";

    // The shared corpus holds the cases between fields; these are each field's own.
    #[test]
    fn malformed_fields_fail_at_their_pointer() {
        let base = json!({"kind": "commit", "ref": COMMIT, "commit": COMMIT, "dirty": false});
        for (field, value, code) in [
            ("kind", json!("branch"), "invalid-type"),
            ("commit", json!(COMMIT.to_ascii_uppercase()), "invalid-commit"),
            ("commit", json!(&COMMIT[..12]), "invalid-commit"),
            ("commit", json!(null), "invalid-type"),
            ("dirty", json!("false"), "invalid-type"),
            ("ref", json!(""), "invalid-type"),
            ("extra", json!(true), "unknown-field"),
        ] {
            let mut malformed = base.clone();
            malformed[field] = value;
            let failure = revision(&malformed, "/provenance/revision").unwrap_err();
            assert_eq!(failure[0].code, code, "{field}");
            assert_eq!(failure[0].path, format!("/provenance/revision/{field}"), "{field}");
        }
    }
}
