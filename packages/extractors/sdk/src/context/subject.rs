//! The anchors of an extraction's subject, and the `presence` they give it.

use super::Context;
use crate::contract::messages;
use crate::declared_scope::within_declared;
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
    /// revision. When every anchor checked is missing, [`Context::finish`]
    /// marks the extraction absent and records them as its missing inputs;
    /// when any exists, it marks the extraction present, and those checked
    /// beside it (a fallback location, say) aren't missing. Check auxiliary
    /// inputs, whose absence leaves the subject in place, with
    /// [`Context::input_exists`].
    pub fn subject_exists(&self, relative: &str) -> Result<bool> {
        let name = anchor_name(relative, false)?;
        // An anchor may leave the project (`..`) but not the repository.
        let path = self.anchor_path(relative, &name)?;
        self.require_in_scope(relative, &name, false)?;
        // One only the declared scope holds is checked among the listed files, as reading it would be refused.
        let listed = name.is_empty() || self.scope().is_none_or(|scope| crate::within(scope, &path));
        let exists = if listed {
            self.exists(relative)?
        } else {
            let inside = format!("{path}/");
            self.repository_files()?
                .iter()
                .any(|file| *file == path || file.starts_with(&inside))
        };
        self.subject_found(relative, exists);
        Ok(exists)
    }

    /// Records `anchor`, an anchor of the subject the extractor checked itself
    /// (with matching rules neither [`Context::subject_exists`] nor
    /// [`Context::subject_matches`] has, such as Node's subpath patterns), as
    /// they record theirs: toward the extraction's `presence`, and as a missing
    /// input when it doesn't `exist` and no anchor does ([`Context::finish`]).
    /// Check that `anchor` is one the extractor may read first, as they do.
    pub fn subject_found(&self, anchor: &str, exists: bool) {
        self.anchor(anchor, exists);
    }

    /// [`Context::subject_exists`] for a glob anchor (in the grammar of
    /// [`crate::glob`]): whether it matches one of `files`, as the extractor
    /// lists them. One that matches none is a missing input when no anchor
    /// exists, as [`Context::subject_exists`] records it. Like a
    /// path anchor, a pattern without a wildcard outside a declared scope is an
    /// error; one with a wildcard is matched within the scope. Its `.` and `..`
    /// steps are resolved by their text, as a path anchor's are, and one that
    /// climbs above the repository is an error. `files` are matched as given:
    /// one that leaves the project (`../shared/*.txt`) matches the files beside
    /// it that `files` hold as [`Context::glob_files`] lists them
    /// (`../shared/b.txt`), so anchor it with the files the extractor selects,
    /// `subject_matches(pattern, &cx.glob_files(pattern, files)?)`, or those it
    /// keeps of them.
    pub fn subject_matches(&self, pattern: &str, files: &[String]) -> Result<bool> {
        let original = pattern;
        let pattern = &self.glob_anchor(pattern)?;
        self.require_in_scope(original, pattern, true)?;
        let matches = self.anchor_matcher(pattern)?.any(files);
        self.subject_found(pattern, matches);
        Ok(matches)
    }

    /// The files the glob anchor `pattern` matches, as the extractor reads them: those of `files` (the project's, as
    /// it lists them), or, for a pattern whose `..` steps leave the project, the revision's files in the scope, each
    /// relative to the project (`../shared/b.txt` from `packages/app`), which [`Context::read_source`] reads. Its `.`
    /// and `..` steps are resolved as [`Context::subject_matches`] resolves them, and one that climbs above the
    /// repository is an error. Anchor the subject with what it selects ([`Context::subject_matches`] over its result),
    /// so a subject that is present is one the extractor reads. A file beside the project is found only when the scope
    /// holds it: the scope is never widened to find one.
    pub fn glob_files(&self, pattern: &str, files: &[String]) -> Result<Vec<String>> {
        let matcher = self.anchor_matcher(&self.glob_anchor(pattern)?)?;
        if matcher.base.is_none() {
            return Ok(files.iter().filter(|file| matcher.matches(file)).cloned().collect());
        }
        Ok(self
            .repository_files()?
            .iter()
            .filter(|file| matcher.matches_repository(file))
            .map(|file| from_project(&matcher.project, file))
            .collect())
    }

    /// [`Context::subject_matches`] for alternative globs an extractor discovers
    /// its subject with when its inputs don't name it, such as `**/*.csproj` and
    /// `**/*.fsproj`: whether any matches one of `files`. Those that match are the
    /// anchors, so an alternative the revision doesn't use isn't recorded as
    /// missing; when none matches, every one is. An alternative without a
    /// wildcard outside a declared scope isn't one this extractor can check, so
    /// it is left out, and it is an error only when every one is.
    pub fn subject_matches_any(&self, patterns: &[&str], files: &[String]) -> Result<bool> {
        // Each as written: subject_matches normalizes it as the glob a built-in selects with does ([`Self::glob_anchor`]).
        let patterns: Vec<&str> = patterns.to_vec();
        // Only an alternative outside the scope is left out: one that isn't a valid anchor is still an error.
        let mut reachable = vec![];
        for pattern in &patterns {
            let name = self.glob_anchor(pattern)?;
            if self.outside_scope(pattern, &name, true)?.is_none() {
                reachable.push(*pattern);
            }
        }
        let patterns = if reachable.is_empty() { patterns } else { reachable };
        let mut matching = vec![];
        for pattern in &patterns {
            if self.anchor_matcher(&self.glob_anchor(pattern)?)?.any(files) {
                matching.push(*pattern);
            }
        }
        let anchors = if matching.is_empty() { &patterns[..] } else { &matching[..] };
        for pattern in anchors {
            self.subject_matches(pattern, files)?;
        }
        Ok(!matching.is_empty())
    }

    /// The glob anchor `pattern` as the extraction names it ([`anchor_name`]),
    /// with its `.` and `..` steps resolved by their text as [`crate::glob`]
    /// resolves them, so it names what a built-in selects with that glob: an
    /// error when it climbs above the repository, or resolves to nothing.
    fn glob_anchor(&self, pattern: &str) -> Result<String> {
        let name = anchor_name(pattern, true)?;
        if !crate::paths::has_dot_steps(pattern) {
            return Ok(name);
        }
        let resolved = crate::paths::glob_pattern(pattern);
        self.anchor_path(pattern, &resolved)?;
        ensure!(
            !resolved.is_empty(),
            say(messages::ANCHOR_INVALID, &[("anchor", &quoted(&Value::from(pattern)))])
        );
        Ok(resolved)
    }

    /// How the glob anchor `pattern`, as [`Context::glob_anchor`] resolves it, matches a file. One whose `..` steps
    /// leave the project is matched beneath the directory those steps reach (`packages` for `../shared/*.txt` from
    /// `packages/app`), taken as the path it is, never as a glob.
    fn anchor_matcher(&self, pattern: &str) -> Result<AnchorMatcher> {
        let project: Vec<String> = self
            .project()
            .split('/')
            .filter(|step| !step.is_empty())
            .map(str::to_owned)
            .collect();
        let climbs = pattern.split('/').take_while(|step| *step == "..").count();
        if climbs == 0 {
            return Ok(AnchorMatcher {
                project,
                base: None,
                glob: crate::glob(pattern)?,
            });
        }
        // One that climbs above the repository is refused before it is matched ([`Context::glob_anchor`]).
        let kept = project.len().saturating_sub(climbs);
        let base = project[..kept].join("/");
        let glob = crate::glob(&pattern.split('/').skip(climbs).collect::<Vec<_>>().join("/"))?;
        Ok(AnchorMatcher {
            project,
            base: Some(base),
            glob,
        })
    }

    /// The anchor `name`, as `relative` gave it, as a repository path: an
    /// error when it leaves the repository.
    fn anchor_path(&self, relative: &str, name: &str) -> Result<String> {
        let outside = || say(messages::ANCHOR_OUTSIDE_PROJECT, &[("anchor", &quoted(&Value::from(relative)))]);
        self.repository_path(name).map_err(|_| anyhow::anyhow!(outside()))
    }

    /// Fails when the anchor `name`, as `relative` gave it, is outside a
    /// declared scope: an error, not absence, since the revision's files there
    /// aren't listed. It is in the scope when [`Context::scope`] or the scope as
    /// declared holds it, the latter matched as the runner matches its globs, so
    /// an anchor a glob declares is absent at a revision that lacks it. A
    /// pattern (`glob`) with a wildcard is matched within the
    /// listed scope instead: the runner expands the scope's own globs against
    /// each revision, so the scope can't tell a pattern whose files the
    /// revision lacks from one outside it.
    fn require_in_scope(&self, relative: &str, name: &str, glob: bool) -> Result<()> {
        if let Some(message) = self.outside_scope(relative, name, glob)? {
            bail!(message);
        }
        Ok(())
    }

    /// What [`Context::require_in_scope`] fails with for the anchor `name`, or
    /// `None` when it's in the scope; an error when it isn't a repository path.
    fn outside_scope(&self, relative: &str, name: &str, glob: bool) -> Result<Option<String>> {
        let Some(scope) = self.scope() else { return Ok(None) };
        if name.is_empty() || glob && name.contains(['*', '?']) {
            return Ok(None);
        }
        let path = self.anchor_path(relative, name)?;
        // The scope as declared, with its globs as written, when it has any.
        let declared: Option<Vec<String>> = self.request["repository"]["declaredScope"]
            .as_array()
            .map(|paths| paths.iter().filter_map(|path| path.as_str().map(str::to_owned)).collect());
        let declared = declared.as_deref();
        if crate::within(scope, &path) || declared.is_some_and(|declared| within_declared(declared, &path)) {
            return Ok(None);
        }
        let named = declared.unwrap_or(scope);
        Ok(Some(say(
            messages::ANCHOR_OUTSIDE_SCOPE,
            &[("anchor", &quoted(&Value::from(path))), ("scope", &named.join(", "))],
        )))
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

    /// The anchors checked that don't exist, when the subject is absent: when
    /// none exists, or the extractor reports it absent itself
    /// (`reported_absent`). Once one exists, those checked beside it aren't
    /// missing.
    pub(super) fn lacking_anchors(&self, reported_absent: bool) -> Vec<String> {
        let subject = self.subject.lock().expect("subject lock");
        if subject.found && !reported_absent {
            return vec![];
        }
        subject.missing.iter().cloned().collect()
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

/// How a glob anchor matches files ([`Context::anchor_matcher`]).
struct AnchorMatcher {
    /// The project's path, in steps.
    project: Vec<String>,
    /// For an anchor that leaves the project, the repository directory its `..` steps reach.
    base: Option<String>,
    /// The anchor, or for one that leaves the project what follows its `..` steps.
    glob: regex::Regex,
}

impl AnchorMatcher {
    /// Whether it matches `file`, relative to the project as an extractor lists it (`a.txt`, or `../shared/b.txt` as
    /// [`Context::glob_files`] lists a file beside the project). One that stays in the project matches only files in it,
    /// so `**/*.txt` never matches `../shared/b.txt`.
    fn matches(&self, file: &str) -> bool {
        match &self.base {
            None => file.split('/').next() != Some("..") && self.glob.is_match(file),
            Some(_) => crate::project_path(&self.project.join("/"), file).is_ok_and(|path| self.matches_repository(&path)),
        }
    }

    /// Whether it matches one of `files` ([`AnchorMatcher::matches`]).
    fn any(&self, files: &[String]) -> bool {
        files.iter().any(|file| self.matches(file))
    }

    /// Whether an anchor that leaves the project matches the repository path `file`: beneath its base, the rest
    /// matching its glob.
    fn matches_repository(&self, file: &str) -> bool {
        let Some(base) = &self.base else {
            return false;
        };
        let rest = if base.is_empty() {
            Some(file)
        } else {
            file.strip_prefix(base.as_str()).and_then(|rest| rest.strip_prefix('/'))
        };
        rest.is_some_and(|rest| self.glob.is_match(rest))
    }
}

/// `file`, a repository path, relative to the project whose path's steps are `project`: `../shared/b.txt` for
/// `packages/shared/b.txt` from `packages/app`, and `a.txt` for `packages/app/a.txt`.
fn from_project(project: &[String], file: &str) -> String {
    let steps: Vec<&str> = file.split('/').collect();
    let common = project.iter().zip(&steps).take_while(|(left, right)| left == right).count();
    let mut relative = vec![".."; project.len() - common];
    relative.extend(&steps[common..]);
    relative.join("/")
}

/// An anchor as the extraction names it: without a leading `./` or a trailing `/`; `""` for the project itself, which
/// only a path anchor (`glob` false) may name, as `""` itself. One that holds a `\`, as no declared path may
/// ([`crate::declared`]), is blank otherwise, or is absolute, is an error; an anchor may leave the project with `..`,
/// but not the repository, which [`Context::subject_exists`] and [`Context::subject_matches`] check.
fn anchor_name(anchor: &str, glob: bool) -> Result<String> {
    if anchor.is_empty() && !glob {
        return Ok(String::new());
    }
    crate::declared(anchor)?;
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
