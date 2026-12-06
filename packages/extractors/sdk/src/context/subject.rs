//! The anchors of an extraction's subject, and the `presence` they give it.

use super::Context;
use anyhow::{Result, ensure};
use serde_json::{Map, Value};
use std::collections::BTreeSet;

/// The anchors of an extraction's subject checked during a run.
#[derive(Default)]
pub(super) struct Subject {
    /// Whether any was checked.
    checked: bool,
    /// Whether any of those exists.
    found: bool,
    /// Those that don't, in byte order.
    missing: BTreeSet<String>,
}

impl Context {
    /// Whether `relative`, an anchor of what the projection describes (its
    /// subject: a workflow, a manifest, a schema file), exists at the examined
    /// revision. One that doesn't is recorded as a missing input, as
    /// [`Context::input_exists`] records it; when every anchor checked is
    /// missing, [`Context::finish`] marks the extraction absent, and present
    /// when any exists. Check auxiliary inputs, whose absence leaves the
    /// subject in place, with [`Context::input_exists`].
    pub fn subject_exists(&self, relative: &str) -> Result<bool> {
        let exists = self.exists(relative)?;
        self.subject_found(relative, exists);
        Ok(exists)
    }

    /// Records `anchor`, an anchor of the subject the extractor checked itself
    /// (with matching rules neither [`Context::subject_exists`] nor
    /// [`Context::subject_matches`] has, such as Node's subpath patterns), as
    /// they record theirs: as a missing input when it doesn't `exist`, and toward
    /// the extraction's `presence` ([`Context::finish`]). Check that `anchor` is
    /// one the extractor may read first, as they do.
    pub fn subject_found(&self, anchor: &str, exists: bool) {
        if !exists {
            self.missing_input(anchor);
        }
        self.anchor(anchor, exists);
    }

    /// [`Context::subject_exists`] for a glob anchor (in the grammar of
    /// [`crate::glob`]): whether it matches one of `files`, as the extractor
    /// lists them. One that matches none is recorded as a missing input.
    pub fn subject_matches(&self, pattern: &str, files: &[String]) -> Result<bool> {
        let pattern = pattern.trim_start_matches("./").trim_end_matches('/');
        ensure!(!pattern.is_empty(), "An anchor of the subject is a nonempty project-relative glob");
        let glob = crate::glob(pattern)?;
        let matches = files.iter().any(|file| glob.is_match(file));
        self.subject_found(pattern, matches);
        Ok(matches)
    }

    /// [`Context::subject_matches`] for alternative globs an extractor discovers
    /// its subject with when its inputs don't name it, such as `**/*.csproj` and
    /// `**/*.fsproj`: whether any matches one of `files`. Those that match are the
    /// anchors, so an alternative the revision doesn't use isn't recorded as
    /// missing; when none matches, every one is.
    pub fn subject_matches_any(&self, patterns: &[&str], files: &[String]) -> Result<bool> {
        // As subject_matches normalizes them, so an alternative is matched as it is anchored.
        let patterns: Vec<&str> = patterns
            .iter()
            .map(|pattern| pattern.trim_start_matches("./").trim_end_matches('/'))
            .collect();
        let mut matching = vec![];
        for pattern in &patterns {
            let glob = crate::glob(pattern)?;
            if files.iter().any(|file| glob.is_match(file)) {
                matching.push(*pattern);
            }
        }
        let anchors = if matching.is_empty() { &patterns[..] } else { &matching[..] };
        for pattern in anchors {
            self.subject_matches(pattern, files)?;
        }
        Ok(!matching.is_empty())
    }

    fn anchor(&self, input: &str, exists: bool) {
        let mut subject = self.subject.lock().expect("subject lock");
        subject.checked = true;
        subject.found |= exists;
        if !exists {
            subject
                .missing
                .insert(input.trim_start_matches("./").trim_end_matches('/').to_owned());
        }
    }

    /// Writes `presence` into `object` when the extractor checked its subject's
    /// anchors and doesn't report it itself; see [`Context::finish`].
    pub(super) fn report_presence(&self, object: &mut Map<String, Value>) -> Result<()> {
        let subject = self.subject.lock().expect("subject lock");
        if subject.checked && !object.contains_key("presence") {
            if !subject.found {
                let items = ["entities", "relationships"]
                    .iter()
                    .any(|key| object.get(*key).and_then(Value::as_array).is_some_and(|items| !items.is_empty()));
                ensure!(
                    !items,
                    "{} found none of its subject ({}) but returned items; return none when its subject is absent",
                    self.extractor,
                    subject.missing.iter().cloned().collect::<Vec<_>>().join(", ")
                );
            }
            let presence = if subject.found { "present" } else { "absent" };
            object.insert("presence".to_owned(), Value::from(presence));
        }
        Ok(())
    }
}
