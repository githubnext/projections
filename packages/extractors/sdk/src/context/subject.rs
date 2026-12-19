//! The anchors of an extraction's subject, and the `presence` they give it.

use super::Context;
use crate::contract::messages;
use crate::say::{quoted, say};
use anyhow::{Result, bail, ensure};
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
        let name = anchor_name(relative, false)?;
        // An anchor may leave the project (`..`) but not the repository.
        self.anchor_path(relative, &name)?;
        self.require_in_scope(relative, &name, false)?;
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
    /// lists them. One that matches none is recorded as a missing input. Like a
    /// path anchor, one outside a declared scope is an error: a pattern
    /// without a wildcard names one path, and one with a wildcard can only
    /// match below the folders before it.
    pub fn subject_matches(&self, pattern: &str, files: &[String]) -> Result<bool> {
        let original = pattern;
        let pattern = &anchor_name(pattern, true)?;
        self.require_in_scope(original, pattern, true)?;
        let glob = crate::glob(pattern)?;
        let matches = files.iter().any(|file| glob.is_match(file));
        self.subject_found(pattern, matches);
        Ok(matches)
    }

    /// [`Context::subject_matches`] for alternative globs an extractor discovers
    /// its subject with when its inputs don't name it, such as `**/*.csproj` and
    /// `**/*.fsproj`: whether any matches one of `files`. Those that match are the
    /// anchors, so an alternative the revision doesn't use isn't recorded as
    /// missing; when none matches, every one is. An alternative outside a
    /// declared scope isn't one this extractor can check, so it is left out,
    /// and it is an error only when every one is.
    pub fn subject_matches_any(&self, patterns: &[&str], files: &[String]) -> Result<bool> {
        // As subject_matches normalizes them, so an alternative is matched as it is anchored.
        let patterns: Vec<&str> = patterns
            .iter()
            .map(|pattern| pattern.trim_start_matches("./").trim_end_matches('/'))
            .collect();
        let reachable: Vec<&str> = patterns
            .iter()
            .copied()
            .filter(|pattern| self.require_in_scope(pattern, pattern, true).is_ok())
            .collect();
        let patterns = if reachable.is_empty() { patterns } else { reachable };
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

    /// The anchor `name`, as `relative` gave it, as a repository path: an
    /// error when it leaves the repository.
    fn anchor_path(&self, relative: &str, name: &str) -> Result<String> {
        let outside = || say(messages::ANCHOR_OUTSIDE_PROJECT, &[("anchor", &quoted(&Value::from(relative)))]);
        self.repository_path(name).map_err(|_| anyhow::anyhow!(outside()))
    }

    /// Fails when the anchor `name`, as `relative` gave it, is outside a
    /// declared scope: an error, not absence, since the revision's files there
    /// aren't listed. A path, or a pattern without a wildcard, must be in the
    /// scope; a pattern with one, only reach into it, since it can match only
    /// below the folders before its first wildcard (`glob`). A path's `*` and
    /// `?` are characters of its name.
    fn require_in_scope(&self, relative: &str, name: &str, glob: bool) -> Result<()> {
        let Some(scope) = self.scope() else { return Ok(()) };
        if name.is_empty() {
            return Ok(());
        }
        let path = self.anchor_path(relative, name)?;
        let segments: Vec<&str> = path.split('/').collect();
        let wildcard = segments.iter().position(|segment| glob && segment.contains(['*', '?']));
        let reachable = match wildcard {
            None => crate::within(scope, &path),
            Some(wildcard) => {
                let folder = segments[..wildcard].join("/");
                folder.is_empty()
                    || scope.iter().any(|entry| {
                        *entry == folder || entry.starts_with(&format!("{folder}/")) || folder.starts_with(&format!("{entry}/"))
                    })
            }
        };
        ensure!(
            reachable,
            say(
                messages::ANCHOR_OUTSIDE_SCOPE,
                &[("anchor", &quoted(&Value::from(path))), ("scope", &scope.join(", "))]
            )
        );
        Ok(())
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
                    say(
                        messages::SUBJECT_ABSENT_WITH_ITEMS,
                        &[("missing", &subject.missing.iter().cloned().collect::<Vec<_>>().join(", "))]
                    )
                );
            }
            let presence = if subject.found { "present" } else { "absent" };
            object.insert("presence".to_owned(), Value::from(presence));
        }
        Ok(())
    }
}

/// An anchor as the extraction names it: without a leading `./` or a trailing `/`; `""` for the project itself, which
/// only a path anchor (`glob` false) may name, as `""` itself. One that is blank otherwise, or absolute, is an error; a
/// path anchor may leave the project with `..`, but not the repository, which [`Context::subject_exists`] checks.
fn anchor_name(anchor: &str, glob: bool) -> Result<String> {
    if anchor.is_empty() && !glob {
        return Ok(String::new());
    }
    let invalid = || say(messages::ANCHOR_INVALID, &[("anchor", &quoted(&Value::from(anchor)))]);
    ensure!(!anchor.trim().is_empty(), invalid());
    if anchor.starts_with('/') {
        bail!(say(messages::ANCHOR_OUTSIDE_PROJECT, &[("anchor", &quoted(&Value::from(anchor)))]));
    }
    let mut name = anchor;
    while let Some(rest) = name.strip_prefix("./") {
        name = rest;
    }
    let name = name.trim_end_matches('/');
    if name.is_empty() || name == "." {
        ensure!(!glob, invalid());
        return Ok(String::new());
    }
    Ok(name.to_owned())
}
