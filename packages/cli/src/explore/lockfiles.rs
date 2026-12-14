//! Proposals for the extractors that read one project's lockfile: `bundler-dependencies` (`Gemfile.lock`) and
//! `mix-dependencies` (`mix.lock`). A lockfile at the root gets the extractor's one proposal, which reads it. Otherwise
//! each top-most directory holding one is proposed on its own, with the extractor's input naming it, at most [`MOST`]
//! of them by path: a project's nested lockfiles (an engine's or a dependency's own) are its business.
//!
//! `bundler-dependencies` reads a gem's `*.gemspec` when it tracks no lockfile, so each gemspec outside every
//! lockfile's project is proposed too (see [`gemspecs`]).

use serde_json::{Value, json};

use super::policies::{Match, Outcome, Policy, Scan};
use super::{candidate, slug};

/// Nested projects proposed at most, per extractor.
const MOST: usize = 8;

/// An extractor that reads one lockfile, the lockfile names it reads, and the input that names a nested one: the
/// lockfile itself (`true`) or its directory (`false`).
const EXTRACTORS: [(&str, &[&str], &str, bool); 2] = [
    ("bundler-dependencies", &["Gemfile.lock", "gems.locked"], "lockfile", true),
    ("mix-dependencies", &["mix.lock"], "root", false),
];

/// Each proposed per nested lockfile, or the template's for the root's.
pub(super) const POLICIES: &[Policy] = &[
    Policy::template(EXTRACTORS[0].0).propose(lockfiles),
    Policy::template(EXTRACTORS[1].0).propose(lockfiles),
];

fn lockfiles<'a>(scan: &Scan<'a>, matched: Vec<Match<'a>>) -> Outcome<'a> {
    Outcome::or_template(candidates(scan.descriptor, &matched, scan.authored), matched)
}

/// The proposals from the detected files `matched` (pattern, file); `None` for another extractor, or when the root
/// has the lockfile, which the extractor's own proposal reads.
pub(super) fn candidates(descriptor: &Value, matched: &[(&str, &String)], authored: &[&Value]) -> Option<Vec<Value>> {
    let (extractor, names, input, file_input) = EXTRACTORS.iter().find(|(id, ..)| descriptor["id"] == *id)?;
    if matched.iter().any(|(_, file)| names.contains(&file.as_str())) {
        return None;
    }
    let mut seen = std::collections::BTreeSet::new();
    let mut found: Vec<(&str, &str, &String)> = matched
        .iter()
        .filter_map(|(pattern, file)| {
            let (directory, name) = file.rsplit_once('/')?;
            names.contains(&name).then_some((directory, *pattern, *file))
        })
        .collect();
    found.sort_by(|a, b| a.0.cmp(b.0).then(a.2.cmp(b.2)));
    found.dedup_by(|later, earlier| later.0 == earlier.0);
    let top: Vec<(&str, &str, &String)> = found
        .iter()
        .filter(|(directory, ..)| {
            !found
                .iter()
                .any(|(other, ..)| other != directory && directory.starts_with(&format!("{other}/")))
        })
        .copied()
        .collect();
    let mut proposals: Vec<Value> = top
        .iter()
        .take(MOST)
        .map(|(directory, pattern, file)| {
            let id = [slug(directory)]
                .into_iter()
                .chain((2..).map(|number| format!("{}-{number}", slug(directory))))
                .map(|suffix| format!("{extractor}-{suffix}"))
                .find(|id| seen.insert(id.clone()))
                .unwrap_or_default();
            let value = if *file_input { file.as_str() } else { directory };
            let mut definition = descriptor["template"].clone();
            definition["id"] = json!(id);
            definition["title"] = json!(format!("{}: {directory}", descriptor["title"].as_str().unwrap_or(extractor)));
            definition["inputs"] = json!({*input: value});
            let adopted = authored
                .iter()
                .find(|item| {
                    item["id"] == id.as_str()
                        || (item["extractor"] == *extractor && target(extractor, &item["inputs"]).as_deref() == Some(value))
                })
                .and_then(|item| item["id"].as_str());
            let basis = json!({"pattern": pattern, "count": 1, "examples": [file], "file": file, "project": directory});
            candidate(descriptor, &id, basis, adopted, definition)
        })
        .collect();
    if *extractor == GEMSPEC_READER {
        let projects: Vec<&str> = found.iter().map(|(directory, ..)| *directory).collect();
        proposals.extend(gemspecs(descriptor, matched, &projects, authored, &mut seen));
    }
    Some(proposals)
}

/// The file `name` in `file`'s directory.
fn beside(file: &str, name: &str) -> String {
    match file.rsplit_once('/') {
        Some((directory, _)) => format!("{directory}/{name}"),
        None => name.to_owned(),
    }
}

/// The extractor that reads a gem's gemspec when it tracks no lockfile.
const GEMSPEC_READER: &str = "bundler-dependencies";

/// Proposals for the `*.gemspec` files among `matched` outside every lockfile's project directory (`projects`; the
/// root has no lockfile): what each gem that tracks no lockfile declares. The root's one gemspec is the extractor's
/// own proposal, which reads it unasked; any other is named with `inputs.gemspec`. At most [`MOST`], by path.
fn gemspecs(
    descriptor: &Value,
    matched: &[(&str, &String)],
    projects: &[&str],
    authored: &[&Value],
    seen: &mut std::collections::BTreeSet<String>,
) -> Vec<Value> {
    fn parent(file: &str) -> &str {
        file.rsplit_once('/').map_or("", |(directory, _)| directory)
    }
    let mut files: Vec<(&str, &String)> = matched
        .iter()
        .filter(|(_, file)| file.ends_with(".gemspec"))
        .filter(|(_, file)| {
            let directory = parent(file);
            !projects
                .iter()
                .any(|project| directory == *project || directory.starts_with(&format!("{project}/")))
        })
        .copied()
        .collect();
    files.sort_by(|a, b| a.1.cmp(b.1));
    let at_root = files.iter().filter(|(_, file)| parent(file).is_empty()).count();
    files
        .iter()
        .take(MOST)
        .map(|(pattern, file)| {
            let own = at_root == 1 && parent(file).is_empty();
            let mut definition = descriptor["template"].clone();
            let id = if own {
                GEMSPEC_READER.to_owned()
            } else {
                let stem = file.strip_suffix(".gemspec").unwrap_or(file);
                [slug(stem)]
                    .into_iter()
                    .chain((2..).map(|number| format!("{}-{number}", slug(stem))))
                    .map(|suffix| format!("{GEMSPEC_READER}-{suffix}"))
                    .find(|id| seen.insert(id.clone()))
                    .unwrap_or_default()
            };
            definition["id"] = json!(id);
            if !own {
                definition["title"] = json!(format!("{}: {file}", descriptor["title"].as_str().unwrap_or(GEMSPEC_READER)));
                definition["inputs"] = json!({"gemspec": file});
            }
            // What it reads, as `target` spells it: the lockfile beside the gemspec, once tracked.
            let value = beside(file, "Gemfile.lock");
            let adopted = authored
                .iter()
                .find(|item| {
                    item["id"] == id.as_str()
                        || (item["extractor"] == GEMSPEC_READER
                            && target(GEMSPEC_READER, &item["inputs"]).as_deref() == Some(value.as_str()))
                })
                .and_then(|item| item["id"].as_str());
            let basis = json!({"pattern": pattern, "count": 1, "examples": [file], "file": file, "project": parent(file)});
            candidate(descriptor, &id, basis, adopted, definition)
        })
        .collect()
}

/// What a definition of `extractor` with `inputs` reads, spelled as the extractor resolves it: the lockfile for
/// `bundler-dependencies`, the project directory for `mix-dependencies` (`.` when unset); `None` for another
/// extractor. Unset and any of the root lockfile names are one target, the root's lockfile: the extractor reads
/// whichever the root has. An invalid path stays as written, matching only itself.
pub(super) fn target(extractor: &str, inputs: &Value) -> Option<String> {
    let (_, names, input, file_input) = EXTRACTORS.iter().find(|(id, ..)| *id == extractor)?;
    // A gemspec named without a lockfile reads the lockfile beside it once one is tracked, as collection does, so that
    // lockfile is its target: it adopts the proposal that reads that lockfile as well as the gemspec's own.
    if *file_input
        && inputs.get(*input).is_none()
        && let Some(gemspec) = inputs.get("gemspec").and_then(Value::as_str)
    {
        let gemspec = projections_extractor_sdk::repository_path(gemspec).unwrap_or_else(|_| gemspec.into());
        return Some(beside(&gemspec, names[0]));
    }
    let resolved = match inputs.get(*input).and_then(Value::as_str) {
        None => String::new(),
        Some(value) => match projections_extractor_sdk::repository_path(value) {
            Ok(path) => path,
            Err(_) => return Some(value.into()),
        },
    };
    Some(match resolved.as_str() {
        "" if *file_input => names[0].into(),
        "" => ".".into(),
        root if *file_input && names.contains(&root) => names[0].into(),
        _ => resolved,
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptor(id: &str) -> Value {
        crate::extractors::catalog()["extractors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == id)
            .unwrap()
            .clone()
    }

    fn matched<'a>(files: &'a [String], pattern: &'a str) -> Vec<(&'a str, &'a String)> {
        files.iter().map(|file| (pattern, file)).collect()
    }

    #[test]
    fn each_top_most_gemfile_lock_is_proposed_with_its_path() {
        // Two applications and an engine inside one of them, with its own lockfile for its own development.
        let files: Vec<String> = [
            "apps/api/Gemfile.lock",
            "apps/web/Gemfile.lock",
            "apps/web/engines/admin/Gemfile.lock",
        ]
        .map(str::to_owned)
        .into();
        let found = candidates(&descriptor("bundler-dependencies"), &matched(&files, "**/Gemfile.lock"), &[]).unwrap();
        let ids: Vec<&str> = found.iter().map(|candidate| candidate["id"].as_str().unwrap()).collect();
        assert_eq!(ids, ["bundler-dependencies-apps-api", "bundler-dependencies-apps-web"]);
        assert_eq!(found[0]["definition"]["inputs"], json!({"lockfile": "apps/api/Gemfile.lock"}));
        assert_eq!(found[0]["definition"]["title"], "Bundler dependencies: apps/api");
        assert_eq!(found[0]["basis"]["project"], "apps/api");
        assert_eq!(found[0]["requiresTrust"], false);
        // A definition reading the same lockfile, however it spells it, adopts it.
        let mine = json!({"id": "mine", "extractor": "bundler-dependencies", "inputs": {"lockfile": "./apps/web//Gemfile.lock"}});
        let found = candidates(&descriptor("bundler-dependencies"), &matched(&files, "**/Gemfile.lock"), &[&mine]).unwrap();
        assert_eq!(found[1]["adopted"], "mine");
        assert!(found[0]["adopted"].is_null());
    }

    #[test]
    fn a_root_lockfile_keeps_the_extractors_own_proposal() {
        let files: Vec<String> = ["Gemfile.lock", "engines/billing/Gemfile.lock"].map(str::to_owned).into();
        let matched: Vec<(&str, &String)> = vec![("Gemfile.lock", &files[0]), ("**/Gemfile.lock", &files[1])];
        assert!(candidates(&descriptor("bundler-dependencies"), &matched, &[]).is_none());
        let files: Vec<String> = ["mix.lock"].map(str::to_owned).into();
        assert!(candidates(&descriptor("mix-dependencies"), &matched_root(&files), &[]).is_none());
        assert!(candidates(&json!({"id": "cargo-dependencies"}), &matched, &[]).is_none());
    }

    fn matched_root(files: &[String]) -> Vec<(&str, &String)> {
        files.iter().map(|file| ("mix.lock", file)).collect()
    }

    #[test]
    fn a_nested_mix_project_is_proposed_with_its_directory() {
        let files: Vec<String> = ["services/notifier/mix.lock"].map(str::to_owned).into();
        let found = candidates(&descriptor("mix-dependencies"), &matched(&files, "**/mix.lock"), &[]).unwrap();
        assert_eq!(found[0]["id"], "mix-dependencies-services-notifier");
        assert_eq!(found[0]["definition"]["inputs"], json!({"root": "services/notifier"}));
        assert_eq!(target("mix-dependencies", &json!({})).as_deref(), Some("."));
        assert_eq!(target("bundler-dependencies", &json!({})).as_deref(), Some("Gemfile.lock"));
        // Unset reads gems.locked where the root has only it, so a definition naming it reads the same.
        assert_eq!(
            target("bundler-dependencies", &json!({"lockfile": "./gems.locked"})),
            target("bundler-dependencies", &json!({}))
        );
        assert_ne!(
            target("bundler-dependencies", &json!({"lockfile": "apps/web/gems.locked"})),
            target("bundler-dependencies", &json!({}))
        );
    }

    #[test]
    fn each_gemspec_without_a_lockfile_is_proposed() {
        // A gem with no lockfile, an example gem beside it, and an application whose lockfile covers its engine's.
        let files: Vec<String> = [
            "apps/web/Gemfile.lock",
            "apps/web/engines/admin/admin.gemspec",
            "examples/ext/ext.gemspec",
            "sidekiq.gemspec",
        ]
        .map(str::to_owned)
        .into();
        let matched: Vec<(&str, &String)> = files
            .iter()
            .map(|file| (if file.contains('/') { "**/*.gemspec" } else { "*.gemspec" }, file))
            .collect();
        let found = candidates(&descriptor("bundler-dependencies"), &matched, &[]).unwrap();
        let ids: Vec<&str> = found.iter().map(|candidate| candidate["id"].as_str().unwrap()).collect();
        assert_eq!(
            ids,
            [
                "bundler-dependencies-apps-web",
                "bundler-dependencies-examples-ext-ext",
                "bundler-dependencies"
            ]
        );
        assert_eq!(found[1]["definition"]["inputs"], json!({"gemspec": "examples/ext/ext.gemspec"}));
        // The root's one gemspec is read unasked: the extractor's own proposal.
        assert!(found[2]["definition"]["inputs"].get("gemspec").is_none());
        // A definition naming the same gemspec adopts it.
        let mine = json!({"id": "mine", "extractor": "bundler-dependencies", "inputs": {"gemspec": "./examples/ext/ext.gemspec"}});
        let found = candidates(&descriptor("bundler-dependencies"), &matched, &[&mine]).unwrap();
        assert_eq!(found[1]["adopted"], "mine");
        // Once the gem tracks its lockfile, which the definition then reads, it adopts the lockfile's proposal too.
        let locked: Vec<String> = ["examples/ext/Gemfile.lock".to_owned()].into();
        let found = candidates(&descriptor("bundler-dependencies"), &matched_lockfiles(&locked), &[&mine]).unwrap();
        assert_eq!(
            (found[0]["id"].as_str(), found[0]["adopted"].as_str()),
            (Some("bundler-dependencies-examples-ext"), Some("mine"))
        );
    }

    fn matched_lockfiles(files: &[String]) -> Vec<(&str, &String)> {
        files.iter().map(|file| ("**/Gemfile.lock", file)).collect()
    }
}
