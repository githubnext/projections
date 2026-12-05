//! A definition's build outputs (`execution.buildOutputs`): files an earlier
//! build step produced, such as exported reports or indexes, rather than files
//! the revision tracks. Git usually ignores them, so the examined tree can't
//! say what they hold; they're read from disk where the revision is on disk and
//! something produced them (the checkout, extracted in place, or a copy the
//! environment's prepare steps ran in), and are unavailable everywhere else.

use std::path::Path;

use anyhow::{Result, bail};
use globset::{GlobBuilder, GlobSet, GlobSetBuilder};
use serde_json::{Value, json};
use sha2::{Digest, Sha256};

use super::{Runner, effective_scope, placement::Placement, revision::Revision, short};

/// The most files a definition's build outputs may match.
const MAX_FILES: usize = 10_000;

/// A definition's build outputs couldn't be found where it was extracted, so
/// the extractor didn't run: an extraction without them would describe a
/// revision that doesn't exist, not this one.
#[derive(Debug)]
pub struct BuildOutputsUnavailable(pub String);

impl std::fmt::Display for BuildOutputsUnavailable {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(&self.0)
    }
}

impl std::error::Error for BuildOutputsUnavailable {}

/// The globs a definition declares in `execution.buildOutputs`, repository-relative.
pub(super) fn declared(definition: &Value) -> Vec<String> {
    let project = crate::project::prefix();
    definition["execution"]["buildOutputs"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .map(|glob| {
            if project.is_empty() {
                glob.to_owned()
            } else {
                format!("{project}/{glob}")
            }
        })
        .collect()
}

/// The directory a glob's matches are all under: its leading segments without
/// glob syntax.
fn base(glob: &str) -> &str {
    let mut end = 0;
    for (index, part) in glob.split('/').enumerate() {
        if part.contains(['*', '?', '[', '{']) {
            break;
        }
        end = if index == 0 { part.len() } else { end + 1 + part.len() };
    }
    &glob[..end]
}

fn matcher(glob: &str) -> Result<GlobSet> {
    let mut set = GlobSetBuilder::new();
    set.add(GlobBuilder::new(glob).literal_separator(true).build()?);
    Ok(set.build()?)
}

/// The regular files under `root` each glob matches, repository-relative, and
/// the globs that match none. Ignored files count; symbolic links and Git's own
/// directories don't, and directories are walked without following links.
pub(super) fn find(root: &Path, globs: &[String]) -> Result<(Vec<String>, Vec<String>)> {
    let mut found = std::collections::BTreeSet::new();
    let mut missing = Vec::new();
    for glob in globs {
        let set = matcher(glob)?;
        let start = base(glob);
        // Walked from the root, so no directory on the way is a link either.
        let toward = |relative: &str| {
            start.is_empty()
                || relative == start
                || start.strip_prefix(relative).is_some_and(|rest| rest.starts_with('/'))
                || relative.strip_prefix(start).is_some_and(|rest| rest.starts_with('/'))
        };
        let mut matched = false;
        let mut pending = vec![String::new()];
        while let Some(relative) = pending.pop() {
            let path = if relative.is_empty() {
                root.to_path_buf()
            } else {
                root.join(&relative)
            };
            let Ok(stat) = std::fs::symlink_metadata(&path) else { continue };
            if stat.is_file() {
                if set.is_match(&relative) {
                    matched = true;
                    found.insert(relative);
                    if found.len() > MAX_FILES {
                        bail!("execution.buildOutputs matches more than {MAX_FILES} files; narrow its globs");
                    }
                }
            } else if stat.is_dir() {
                for entry in std::fs::read_dir(&path)? {
                    let entry = entry?;
                    let Some(name) = entry.file_name().to_str().map(str::to_owned) else {
                        continue;
                    };
                    if name == ".git" {
                        continue;
                    }
                    let child = if relative.is_empty() { name } else { format!("{relative}/{name}") };
                    if toward(&child) {
                        pending.push(child);
                    }
                }
            }
        }
        if !matched {
            missing.push(glob.clone());
        }
    }
    Ok((found.into_iter().collect(), missing))
}

/// The files under `root` `definition`'s declared build outputs match now,
/// repository-relative; none when it declares none or they can't be listed.
#[expect(
    clippy::disallowed_methods,
    reason = "listing fails only past MAX_FILES, which extracting reports; a watcher fingerprints the rest of the tree all the same"
)]
pub fn matching(root: &Path, definition: &Value) -> Vec<String> {
    find(root, &declared(definition)).map(|(files, _)| files).unwrap_or_default()
}

/// Each file's `{path, sha256}`, reading it from `root`.
pub(super) fn digests(root: &Path, files: &[String]) -> Result<Vec<Value>> {
    files
        .iter()
        .map(|file| {
            let mut hasher = Sha256::new();
            let mut reader = std::fs::File::open(root.join(file))?;
            std::io::copy(&mut reader, &mut hasher)?;
            Ok(json!({"path": file, "sha256": format!("{:x}", hasher.finalize())}))
        })
        .collect()
}

/// The build outputs `definition` declares as they are under `root` now,
/// `{path, sha256}` each; a glob that matches nothing adds none.
pub(super) fn current(root: &Path, definition: &Value) -> Result<Vec<Value>> {
    let (files, _) = find(root, &declared(definition))?;
    digests(root, &files)
}

/// Copies the build outputs `outputs` names (`{path, sha256}`) from `from` to
/// `to`, the same paths under each.
pub(super) fn copy_into(from: &Path, to: &Path, outputs: &[Value]) -> Result<()> {
    for file in outputs.iter().filter_map(|file| file["path"].as_str()) {
        let target = to.join(file);
        if let Some(parent) = target.parent() {
            std::fs::create_dir_all(parent)?;
        }
        std::fs::copy(from.join(file), target)?;
    }
    Ok(())
}

impl Runner {
    /// The build outputs a placed extractor is given, `{path, sha256}` each, or
    /// [`BuildOutputsUnavailable`] when a declared glob matches nothing where it
    /// runs. They're looked for in the checkout extracted in place, and in a
    /// workspace or copy only once the environment's prepare steps ran there:
    /// anything else on disk there was left by another revision.
    pub(super) fn build_outputs(&self, examined: &Revision, definition: &Value, placement: &mut Placement) -> Result<Vec<Value>> {
        let globs = declared(definition);
        if globs.is_empty() {
            return Ok(Vec::new());
        }
        let revision = match examined.repository["kind"].as_str() {
            Some("commit") => short(examined.repository["commit"].as_str().unwrap_or_default()).to_owned(),
            _ => "the working tree".to_owned(),
        };
        let root = placement
            .root
            .clone()
            .filter(|_| placement.mode == "in-place" || !placement.prepared.is_empty());
        let Some(root) = root else {
            let read = match placement.mode {
                "git-objects" => "read from Git objects, which hold only what the commit tracks",
                "workspace" => "extracted in a workspace where no prepare step produced them",
                _ => "extracted in a temporary copy where no prepare step produced them",
            };
            bail!(BuildOutputsUnavailable(format!(
                "Build outputs unavailable at {revision}: it was {read} ({}). Extract the checkout in place after the step that produces them, reuse its CI extraction (--ci), or declare prepare steps in .github/projections/environment.json that produce them",
                globs.join(", ")
            )));
        };
        let (files, missing) = find(&root, &globs)?;
        if !missing.is_empty() {
            let produced = if placement.mode == "in-place" {
                "Run the step that produces them before extracting"
            } else {
                "The environment's prepare steps didn't produce them"
            };
            bail!(BuildOutputsUnavailable(format!(
                "Build outputs unavailable at {revision}: no file matches {}. {produced}",
                missing.join(", ")
            )));
        }
        if let Some(scope) = effective_scope(definition)
            && let Some(outside) = files.iter().find(|file| !projections_extractor_sdk::within(&scope, file))
        {
            bail!(
                "Build output {outside} is outside the definition's scope ({}); add it to execution.scope",
                scope.join(", ")
            );
        }
        placement.limitations.push(format!(
            "Read {} matching execution.buildOutputs ({}) from disk: build output the examined tree doesn't hold, recorded with its digests.",
            if files.len() == 1 { "1 file".to_owned() } else { format!("{} files", files.len()) },
            globs.join(", ")
        ));
        digests(&root, &files)
    }

    /// Labels the extraction `stale` when the build outputs its extractor was
    /// given no longer hold what they did when it started: the declared globs,
    /// matched again, name other files or the same files hold other bytes.
    pub(super) fn check_build_outputs(&self, definition: &Value, placement: &mut Placement) {
        let Some(root) = &placement.root else { return };
        if placement.build_outputs.is_empty() {
            return;
        }
        if !current(root, definition).is_ok_and(|now| now == placement.build_outputs) {
            placement.fidelity = "stale";
            placement.limitations.push(
                "Build outputs changed while the extractor ran, so this extraction may describe neither version; extract again.".into(),
            );
        }
    }
}

/// Whether an upstream extraction this run was given went stale, or read other
/// build outputs than `build_outputs` (they changed in between). `upstream`
/// holds each one's `provenance.execution`; one CI published read CI's build
/// outputs, not these.
pub(super) fn upstream_changed(upstream: &[Value], build_outputs: &[Value]) -> bool {
    upstream.iter().any(|execution| {
        let outputs = execution["buildOutputs"].as_array().map_or(&[][..], Vec::as_slice);
        execution["fidelity"] == "stale" || (!build_outputs.is_empty() && execution["source"] != "ci" && outputs != build_outputs)
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_glob_is_walked_from_its_literal_directory() {
        assert_eq!(base("target/rewrite/datatables/**/*.csv"), "target/rewrite/datatables");
        assert_eq!(base("index.scip"), "index.scip");
        assert_eq!(base("**/*.csv"), "");
        assert_eq!(base("build/report-*.json"), "build");
    }

    #[test]
    fn finds_ignored_files_and_names_globs_that_match_nothing() {
        let root = tempfile::tempdir().unwrap();
        let tables = root.path().join("target/rewrite/datatables/2026-12-04_10-00-00");
        std::fs::create_dir_all(&tables).unwrap();
        std::fs::write(tables.join("org.openrewrite.java.table.TypeUses.csv"), "a\n").unwrap();
        std::fs::write(tables.join("notes.txt"), "b\n").unwrap();
        std::fs::write(root.path().join(".gitignore"), "target/\n").unwrap();
        let (files, missing) = find(
            root.path(),
            &["target/rewrite/datatables/**/*.csv".into(), "coverage/**/*.xml".into()],
        )
        .unwrap();
        assert_eq!(
            files,
            ["target/rewrite/datatables/2026-12-04_10-00-00/org.openrewrite.java.table.TypeUses.csv"]
        );
        assert_eq!(missing, ["coverage/**/*.xml"]);
        let digests = digests(root.path(), &files).unwrap();
        assert_eq!(
            digests[0]["sha256"],
            "87428fc522803d31065e7bce3cf03fe475096631e5e07bbd7a0fde60c4cf25c7"
        );
    }

    #[test]
    fn a_stale_upstream_or_one_that_read_other_build_outputs_is_a_change() {
        let read = [json!({"path": "index.scip", "sha256": "a"})];
        let upstream =
            |fidelity: &str, source: &str, outputs: Value| json!({"source": source, "fidelity": fidelity, "buildOutputs": outputs});
        assert!(!upstream_changed(&[upstream("exact", "local-in-place", json!(read))], &read));
        assert!(upstream_changed(&[upstream("stale", "local-in-place", json!(read))], &read));
        assert!(upstream_changed(&[upstream("stale", "local-in-place", json!([]))], &[]));
        // Rebuilt after the upstream extraction read it: the same path, other bytes.
        let rebuilt = json!([{"path": "index.scip", "sha256": "b"}]);
        assert!(upstream_changed(&[upstream("exact", "local-in-place", rebuilt.clone())], &read));
        assert!(upstream_changed(&[json!({"source": "local-in-place", "fidelity": "exact"})], &read));
        // CI's upstream extraction read CI's build outputs.
        assert!(!upstream_changed(&[upstream("exact", "ci", rebuilt)], &read));
    }

    #[cfg(unix)]
    #[test]
    fn symbolic_links_are_neither_matched_nor_followed() {
        let root = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        std::fs::write(outside.path().join("secret.csv"), "x\n").unwrap();
        std::fs::create_dir_all(root.path().join("build")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("build/linked")).unwrap();
        std::os::unix::fs::symlink(outside.path().join("secret.csv"), root.path().join("build/direct.csv")).unwrap();
        std::os::unix::fs::symlink(outside.path(), root.path().join("target")).unwrap();
        let (files, missing) = find(root.path(), &["build/**/*.csv".into(), "target/*.csv".into()]).unwrap();
        assert!(files.is_empty());
        assert_eq!(missing, ["build/**/*.csv", "target/*.csv"]);
    }
}
