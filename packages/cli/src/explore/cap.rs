//! Which per-project candidates `explore --sweep` tries. An extractor that reads one project (or one file) at a time
//! and can't show several in one picture is proposed once per project, and a monorepo can have dozens: each would be
//! extracted on every change swept. So of each extractor's candidates, the sweep tries the [`PER_EXTRACTOR`] whose files
//! the most of the swept changes touched (a pre-signal from Git alone, extracting nothing), and lists the rest as not
//! swept, with their counts, for `--all` or `-p` to include.

use crate::{runtime::Runner, sweep::Change};
use anyhow::Result;
use serde_json::{Value, json};
use std::collections::{BTreeMap, HashMap};
use std::path::Path;

/// Candidates of one extractor swept at most: as many as `explore` lists before summarizing the rest, so the sweep
/// covers the projects the list shows. At the default 20 changes that is at most 100 extractions an extractor, a few
/// minutes for one that builds or type-checks a project, rather than one per project per change.
pub const PER_EXTRACTOR: usize = super::PER_FILE_SHOWN;

/// What a sweep leaves out: per candidate not swept, its ID, extractor and pre-signal (`touched`), most touched first;
/// and the pre-signal of every candidate of an extractor that was capped.
#[derive(Default)]
pub struct Capped {
    pub not_swept: Vec<Value>,
    pub touched: HashMap<String, usize>,
}

impl Capped {
    /// The IDs left out.
    pub fn ids(&self) -> Vec<&str> {
        self.not_swept.iter().filter_map(|row| row["projection"].as_str()).collect()
    }

    /// A note for the sweep's notes: how many of which extractors' candidates were left out, and how to include them.
    pub fn note(&self, changes: usize) -> Option<String> {
        if self.not_swept.is_empty() {
            return None;
        }
        let mut counts = BTreeMap::<&str, usize>::new();
        for row in &self.not_swept {
            *counts.entry(row["extractor"].as_str().unwrap_or_default()).or_default() += 1;
        }
        let left: Vec<String> = counts.iter().map(|(extractor, count)| format!("{count} {extractor}")).collect();
        Some(format!(
            "Swept {PER_EXTRACTOR} candidates per extractor, those whose files the most of these {changes} changes touched; \
             not swept: {} (listed with their counts). Sweep them all with --all, or name some with -p <id>",
            left.join(", ")
        ))
    }

    /// The candidates not swept, as text: each with how many changes touched its files, and how to include them.
    pub fn text(&self, changes: usize) -> String {
        if self.not_swept.is_empty() {
            return String::new();
        }
        let width = self.ids().iter().map(|id| id.len()).max().unwrap_or(0);
        let mut text = format!(
            "\nNot swept: of each extractor's per-project candidates, the sweep tried the {PER_EXTRACTOR} whose files the most of these {changes} changes touched.\n"
        );
        for row in &self.not_swept {
            let touched = row["touched"].as_u64().unwrap_or(0);
            text.push_str(&format!(
                "  {:width$}  {touched} of {changes} change{} touched it\n",
                row["projection"].as_str().unwrap_or_default(),
                if changes == 1 { "" } else { "s" }
            ));
        }
        text.push_str("Sweep them too: projections explore --sweep --all, or only some: projections explore --sweep -p <id>...\n");
        text
    }
}

/// What `explore` says when a sweep would leave some of `candidates` out (an extractor has more per-project candidates
/// than it sweeps), else nothing.
pub fn hint(candidates: &[Value]) -> String {
    let mut counts = BTreeMap::<&str, usize>::new();
    for candidate in candidates
        .iter()
        .filter(|candidate| candidate["adopted"].is_null() && scope(candidate).is_some())
    {
        *counts.entry(candidate["extractor"].as_str().unwrap_or_default()).or_default() += 1;
    }
    if counts.values().all(|count| *count <= PER_EXTRACTOR) {
        return String::new();
    }
    format!(
        "\nA sweep tries {PER_EXTRACTOR} candidates per extractor, those whose files recent changes touched most; --all tries every one."
    )
}

/// The directory (or file) a candidate reads: its project, else the one file it reads. `None` for a candidate of the
/// whole repository.
fn scope(candidate: &Value) -> Option<&str> {
    let basis = &candidate["basis"];
    basis["project"].as_str().or_else(|| basis["file"].as_str())
}

/// Whether `path` is `scope` or within it; the empty scope (the root) holds everything.
fn within(path: &str, scope: &str) -> bool {
    scope.is_empty() || path == scope || path.strip_prefix(scope).is_some_and(|rest| rest.starts_with('/'))
}

/// The candidates to leave out of a sweep of `changes`: of each extractor with more than [`PER_EXTRACTOR`] candidates
/// that aren't adopted, all but the most touched (ties in explore's order). `changed` holds the files (relative to the
/// project) each swept change touched.
pub fn select(candidates: &[Value], changed: &[Vec<String>]) -> Capped {
    let mut by_extractor = BTreeMap::<&str, Vec<&Value>>::new();
    for candidate in candidates.iter().filter(|candidate| candidate["adopted"].is_null()) {
        if scope(candidate).is_some() {
            by_extractor
                .entry(candidate["extractor"].as_str().unwrap_or_default())
                .or_default()
                .push(candidate);
        }
    }
    let mut capped = Capped::default();
    for (extractor, group) in by_extractor {
        if group.len() <= PER_EXTRACTOR {
            continue;
        }
        let scopes: Vec<&str> = group.iter().filter_map(|candidate| scope(candidate)).collect();
        let mut counts = vec![0usize; group.len()];
        for files in changed {
            let mut hit = vec![false; group.len()];
            for file in files {
                // A file is its innermost project's (every candidate's that reads that project): a nested project's
                // change isn't the one around it's.
                let innermost = scopes.iter().filter(|scope| within(file, scope)).map(|scope| scope.len()).max();
                for (index, scope) in scopes.iter().enumerate() {
                    if innermost == Some(scope.len()) && within(file, scope) {
                        hit[index] = true;
                    }
                }
            }
            for (count, hit) in counts.iter_mut().zip(hit) {
                *count += usize::from(hit);
            }
        }
        let mut ranked: Vec<usize> = (0..group.len()).collect();
        ranked.sort_by_key(|index| std::cmp::Reverse(counts[*index]));
        for (rank, index) in ranked.into_iter().enumerate() {
            let id = group[index]["id"].as_str().unwrap_or_default();
            capped.touched.insert(id.to_owned(), counts[index]);
            if rank >= PER_EXTRACTOR {
                capped
                    .not_swept
                    .push(json!({"projection": id, "extractor": extractor, "touched": counts[index]}));
            }
        }
    }
    capped
}

/// The files each of `changes` touched, relative to the project at `root` (those outside it left out): one `git diff`
/// per change, which reads no file and extracts nothing.
pub fn changed_files(runner: &Runner, root: &Path, changes: &[Change]) -> Result<Vec<Vec<String>>> {
    let prefix = crate::project::prefix();
    changes
        .iter()
        .map(|change| {
            let listed = runner.git(
                root,
                &["diff", "--name-only", "--no-renames", "-z", &change.before, &change.after],
                None,
                64 * 1024 * 1024,
            )?;
            Ok(listed
                .split(|byte| *byte == 0)
                .filter(|path| !path.is_empty())
                .map(|path| String::from_utf8_lossy(path).into_owned())
                .filter_map(|path| match prefix {
                    "" => Some(path),
                    prefix => path.strip_prefix(&format!("{prefix}/")).map(str::to_owned),
                })
                .collect())
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn candidate(id: &str, extractor: &str, project: &str) -> Value {
        json!({"id": id, "extractor": extractor, "adopted": null, "basis": {"project": project, "file": format!("{project}/x.csproj")}})
    }

    fn files(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| (*path).to_owned()).collect()
    }

    #[test]
    fn each_extractor_sweeps_its_most_touched_projects_and_lists_the_rest() {
        let mut candidates: Vec<Value> = (0..8)
            .map(|index| {
                candidate(
                    &format!("dotnet-public-api-p{index}"),
                    "dotnet-public-api",
                    &format!("src/P{index}"),
                )
            })
            .collect();
        // Few enough of another extractor are all swept, as are adopted ones and those of the whole repository.
        candidates.push(candidate("dotnet-di-a", "dotnet-di", "src/A"));
        candidates.push(json!({"id": "workspace-dependencies", "extractor": "workspace-dependencies", "adopted": null, "basis": {"pattern": "**/package.json"}}));
        let mut adopted = candidate("dotnet-public-api-kept", "dotnet-public-api", "src/Kept");
        adopted["adopted"] = json!("kept");
        candidates.push(adopted);
        let changed = vec![
            files(&["src/P7/Api.cs", "src/P7/Other.cs", "src/P3/A.cs"]),
            files(&["src/P7/Api.cs", "src/P5/B.cs"]),
            files(&["src/P7/C.cs", "src/P3/C.cs", "src/P30/D.cs", "README.md"]),
            files(&["src/P1/Nested/E.cs", "src/A/F.cs"]),
        ];
        let capped = select(&candidates, &changed);
        // Ranked by the changes that touched each one, once a change however many files; ties in explore's order.
        // `src/P30` isn't within `src/P3`.
        assert_eq!(
            capped.ids(),
            ["dotnet-public-api-p2", "dotnet-public-api-p4", "dotnet-public-api-p6"]
        );
        assert_eq!(capped.touched["dotnet-public-api-p7"], 3);
        assert_eq!(capped.touched["dotnet-public-api-p3"], 2);
        assert_eq!(capped.touched["dotnet-public-api-p1"], 1);
        assert_eq!(
            capped.not_swept[0],
            json!({"projection": "dotnet-public-api-p2", "extractor": "dotnet-public-api", "touched": 0})
        );
        assert!(!capped.touched.contains_key("dotnet-di-a"));
        let note = capped.note(4).unwrap();
        assert!(note.contains("not swept: 3 dotnet-public-api"), "{note}");
        assert!(capped.text(4).contains("--all"));
        // Nothing capped, nothing said.
        let few = select(&candidates[..5], &changed);
        assert!(few.not_swept.is_empty() && few.note(4).is_none() && few.text(4).is_empty());
    }

    #[test]
    fn a_file_counts_for_its_innermost_project() {
        let mut candidates: Vec<Value> = (0..5)
            .map(|index| candidate(&format!("ts-{index}"), "typescript-public-api", &format!("packages/p{index}")))
            .collect();
        candidates.insert(0, candidate("ts-root", "typescript-public-api", ""));
        let capped = select(&candidates, &[files(&["packages/p2/src/index.ts"]), files(&["src/main.ts"])]);
        assert_eq!(capped.touched["ts-2"], 1);
        assert_eq!(capped.touched["ts-root"], 1);
        assert_eq!(capped.ids(), ["ts-4"]);
        // Candidates reading the same project (two in one directory) are each credited with its changes.
        let mut same: Vec<Value> = (0..5)
            .map(|index| candidate(&format!("d-{index}"), "dotnet-public-api", &format!("src/P{index}")))
            .collect();
        same.insert(0, candidate("d-shared-a", "dotnet-public-api", "src/Shared"));
        same.insert(1, candidate("d-shared-b", "dotnet-public-api", "src/Shared"));
        let capped = select(&same, &[files(&["src/Shared/A.cs"]), files(&["src/Shared/B.cs"])]);
        assert_eq!((capped.touched["d-shared-a"], capped.touched["d-shared-b"]), (2, 2));
        assert_eq!(capped.ids(), ["d-3", "d-4"]);
    }
}
