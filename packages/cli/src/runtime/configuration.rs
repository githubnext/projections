//! The configuration record each extraction keeps (`provenance.configuration`):
//! the repository files its definition declares as configuration (its
//! `configuration` globs and its built-in extractor's own, such as
//! OpenRewrite's `rewrite.yml`), as they were at the examined revision. A
//! change to one reads exactly like a change to the code, so a comparison
//! whose sides' records differ says its changes may come from it
//! ([`projections_engine::attribution`]).

use std::collections::BTreeSet;

use anyhow::{Result, bail};
use globset::{GlobBuilder, GlobSetBuilder};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{Runner, revision::Revision};

/// The most files a configuration record names, as `provenance.configuration.files` allows.
const MAX_FILES: usize = 1_000;
/// The longest declared glob or file path a record keeps, as the schema's repository paths are, in characters.
const MAX_GLOB_LENGTH: usize = 1_024;
/// How many configuration files are read at once: their digests are taken batch by batch, so a record never holds
/// every matched file's bytes at once.
const READ_BATCH: usize = 32;
/// Git's mode for a symbolic link.
const SYMLINK_MODE: &str = "120000";
/// The characters a glob gives meaning to, which a literal directory name in one must escape.
const GLOB_SYNTAX: [char; 5] = ['*', '?', '[', '{', '}'];

/// `literal`, a path, as a glob that matches exactly it: each glob character as a one-character class (`[*]`).
pub(super) fn glob_literal(literal: &str) -> String {
    literal
        .chars()
        .map(|character| {
            if GLOB_SYNTAX.contains(&character) {
                format!("[{character}]")
            } else {
                character.to_string()
            }
        })
        .collect()
}

/// The configuration globs that apply to `definition`, repository-relative,
/// sorted and each once: its own `configuration` and its built-in extractor's.
/// The project's directory is literal in them, whatever characters it holds
/// (`apps/[ab]`); the declared globs keep their syntax. A glob that leaves the
/// repository names nothing in it.
pub(super) fn declared(definition: &Value) -> Vec<String> {
    let own = definition["configuration"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str);
    let builtin = crate::extractors::configuration(definition);
    let project = glob_literal(crate::project::prefix());
    own.map(str::to_owned)
        .chain(builtin)
        .filter_map(|glob| projections_extractor_sdk::project_path(&project, &glob).ok())
        .filter(|glob| !glob.is_empty() && glob.chars().count() <= MAX_GLOB_LENGTH)
        .collect::<BTreeSet<_>>()
        .into_iter()
        .collect()
}

/// Whether a revision's `file` can be a configuration file: a regular file, not a symbolic link (whose recorded bytes
/// would be its target's name, and which Windows checkouts leave out, so one side would lack it), and, for a revision
/// on disk, there (a sparse checkout lists files it left out, which Git doesn't report as deleted).
fn readable(revision: &Revision, file: &str) -> bool {
    // A path longer than a saved record's paths may be can't be recorded.
    if file.chars().count() > MAX_GLOB_LENGTH || revision.entries.get(file).is_some_and(|(mode, _)| mode == SYMLINK_MODE) {
        return false;
    }
    revision
        .directory()
        .is_none_or(|root| std::fs::symlink_metadata(root.join(file)).is_ok_and(|stat| stat.is_file()))
}

/// A configuration file's digest: the SHA-256 of its bytes with each CRLF line
/// ending read as LF, so a checkout that converts line endings (Git's
/// `core.autocrlf` on Windows) records the same file as one that doesn't.
pub(super) fn digest(bytes: &[u8]) -> String {
    let mut hasher = Sha256::new();
    let mut start = 0;
    for (index, pair) in bytes.windows(2).enumerate() {
        if pair == b"\r\n" {
            hasher.update(&bytes[start..index]);
            start = index + 1;
        }
    }
    hasher.update(&bytes[start..]);
    format!("{:x}", hasher.finalize())
}

impl Runner {
    /// `definition`'s configuration record at `examined`: the globs that
    /// apply, and each file they match there with its [`digest`]. A glob that
    /// matches nothing at this revision records nothing; the other side's
    /// record says whether that is a change.
    pub(super) fn configuration_record(&self, examined: &Revision, definition: &Value) -> Result<Value> {
        let declared = declared(definition);
        let mut globs = GlobSetBuilder::new();
        for glob in &declared {
            globs.add(GlobBuilder::new(glob).literal_separator(true).build()?);
        }
        let globs = globs.build()?;
        let files: Vec<String> = examined
            .files
            .iter()
            .filter(|file| globs.is_match(file.as_str()) && readable(examined, file))
            .cloned()
            .collect();
        if files.len() > MAX_FILES {
            bail!("The definition's configuration matches more than {MAX_FILES} files; narrow its globs");
        }
        let mut recorded = Vec::with_capacity(files.len());
        for batch in files.chunks(READ_BATCH) {
            for (path, bytes) in batch.iter().zip(self.read_entries(examined, batch)?) {
                recorded.push(json!({"path": path, "sha256": digest(&bytes)}));
            }
        }
        Ok(json!({"declared": declared, "files": recorded}))
    }

    /// Takes a CI extraction's configuration record again for `examined`, with
    /// the definition it is restamped with, whose `configuration` may differ
    /// from the one CI applied. An extraction saved before Projections recorded
    /// it stays unrecorded: its release is CI's to say.
    pub(super) fn rerecord_configuration(&self, document: &mut Value, examined: &Revision, definition: &Value) -> Result<()> {
        if document["provenance"].get("configuration").is_some() {
            document["provenance"]["configuration"] = self.configuration_record(examined, definition)?;
        }
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::digest;

    #[test]
    fn line_endings_never_change_a_digest() {
        assert_eq!(digest(b"type: a\r\nname: b\r\n"), digest(b"type: a\nname: b\n"));
        assert_eq!(digest(b"a\r\n"), digest(b"a\n"));
    }

    #[test]
    fn a_literal_path_escapes_its_glob_characters() {
        use super::glob_literal;
        assert_eq!(glob_literal("apps/[ab]"), "apps/[[]ab]");
        assert_eq!(glob_literal("a*b?{c}"), "a[*]b[?][{]c[}]");
        let glob = globset::GlobBuilder::new(&format!("{}/rewrite.yml", glob_literal("apps/[ab]")))
            .literal_separator(true)
            .build()
            .unwrap()
            .compile_matcher();
        assert!(glob.is_match("apps/[ab]/rewrite.yml"));
        assert!(!glob.is_match("apps/a/rewrite.yml"));
    }

    #[test]
    fn content_and_lone_carriage_returns_do() {
        assert_ne!(digest(b"type: a\n"), digest(b"type: b\n"));
        assert_ne!(digest(b"a\rb"), digest(b"a\nb"));
        assert_eq!(digest(b""), format!("{:x}", <sha2::Sha256 as sha2::Digest>::digest(b"")));
    }
}
