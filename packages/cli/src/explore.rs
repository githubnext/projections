//! `projections explore`: which projections apply to this repository, found
//! from the files it holds and offered as trial definitions without writing
//! anything. Each built-in extractor's descriptor declares the files that
//! mean it may apply (`detects`); a candidate says which pattern matched and
//! the first matching files.

use crate::{extractors, runtime::Runner};
use anyhow::{Context, Result};
pub use named::adoptable;
use serde_json::{Value, json};
use std::path::Path;
pub(crate) use typescript::tsconfig::jsonc;

mod aspire;
mod authored;
mod azure;
pub mod cap;
mod committed;
mod django;
mod dotnet;
mod efcore;
mod elixir;
mod evidence;
mod go;
mod ids;
mod jpa;
mod lockfiles;
mod named;
mod needs;
mod nestjs;
mod nuget;
mod openapi;
mod prisma;
mod python;
mod rust;
mod scip;
mod spring;
mod steps;
mod templates;
mod terraform;
mod tetragon;
mod timeouts;
mod typescript;
mod vendored;

use authored::authored;

/// Files listed at most, so discovery stays bounded in very large checkouts.
const MAX_FILES: usize = 200_000;
/// Matching files named in a candidate's basis.
const EXAMPLES: usize = 3;
/// Per-file candidates of one extractor the text lists before summarizing the rest.
const PER_FILE_SHOWN: usize = 5;
/// Directories whose files never propose a projection: tests, fixtures,
/// examples and vendored code describe other systems, and Projections' own
/// files describe projections.
const IGNORED: [&str; 10] = [
    "test",
    "tests",
    "__tests__",
    "testdata",
    "fixtures",
    "examples",
    "vendor",
    "node_modules",
    "third_party",
    ".github/projections",
];

pub(super) fn ignored(path: &str) -> bool {
    IGNORED
        .iter()
        .any(|directory| path.starts_with(&format!("{directory}/")) || path.contains(&format!("/{directory}/")))
}

/// A glob over repository-relative `/` paths: `**/` any directories (or
/// none), `*` any characters within one segment, `?` one.
fn glob(pattern: &str) -> Result<regex::Regex> {
    let mut expression = String::from("^");
    let mut rest = pattern;
    while !rest.is_empty() {
        if let Some(tail) = rest.strip_prefix("**/") {
            expression.push_str("(?:.*/)?");
            rest = tail;
        } else if let Some(tail) = rest.strip_prefix("**") {
            expression.push_str(".*");
            rest = tail;
        } else {
            let character = rest.chars().next().unwrap();
            match character {
                '*' => expression.push_str("[^/]*"),
                '?' => expression.push_str("[^/]"),
                other => expression.push_str(&regex::escape(&other.to_string())),
            }
            rest = &rest[character.len_utf8()..];
        }
    }
    expression.push('$');
    regex::Regex::new(&expression).with_context(|| format!("Invalid detection pattern {pattern}"))
}

/// Files Git tracks or would track in the working tree, sorted, including those in [`IGNORED`] directories.
fn files(runner: &Runner, root: &Path) -> Result<Vec<String>> {
    let listed = runner.git(
        root,
        &["ls-files", "-z", "--cached", "--others", "--exclude-standard"],
        None,
        64 * 1024 * 1024,
    )?;
    let mut files: Vec<String> = listed
        .split(|byte| *byte == 0)
        .filter(|path| !path.is_empty())
        .take(MAX_FILES)
        .map(|path| String::from_utf8_lossy(path).into_owned())
        // A nested project proposes from its own files.
        .filter(|path| crate::project::prefix().is_empty() || path.starts_with(&format!("{}/", crate::project::prefix())))
        .collect();
    files.sort();
    files.dedup();
    Ok(files)
}

/// Whether the patterns match any file: everything in the repository (`*`, `**/*`).
fn generic(patterns: &[Value]) -> bool {
    patterns.iter().all(|pattern| pattern == "*" || pattern == "**/*")
}

/// The candidates for the project in the repository at `root`, its paths
/// relative to the project: one per built-in extractor
/// whose detection patterns match (or, for one that reads a single file of
/// several, one per matching file), specific ones first. Files
/// `.gitattributes` marks vendored or generated propose nothing, and a
/// candidate of the whole repository excludes them. A candidate whose
/// extractor or ID an authored definition already uses is marked `adopted`.
pub fn candidates(runner: &Runner, root: &Path) -> Result<Vec<Value>> {
    requested(runner, root, &[])
}

/// [`candidates`], with those explore offers only when asked for when `ids` names them: `django-schema`, which runs
/// the project, where `django-migrations` reads its migrations.
pub fn requested(runner: &Runner, root: &Path, ids: &[String]) -> Result<Vec<Value>> {
    let every = files(runner, root)?;
    let listed: Vec<String> = every.iter().filter(|path| !ignored(path)).cloned().collect();
    let marked = vendored::marked(runner, root, &listed)?;
    // A nested project's definitions name its files relative to it.
    let project = |path: &String| match crate::project::prefix() {
        "" => path.clone(),
        prefix => path.strip_prefix(&format!("{prefix}/")).unwrap_or(path).to_owned(),
    };
    let listed: Vec<String> = listed.iter().map(project).collect();
    // Every file of the revision, as an extractor that reads them all (restoring every project, say) sees it.
    let every: Vec<String> = every.iter().map(project).collect();
    let vendored: std::collections::BTreeSet<String> = marked.vendored.iter().map(project).collect();
    let marked: std::collections::BTreeSet<String> = marked.all().iter().map(project).collect();
    let exclusions = vendored::exclusions(&listed, &marked);
    // A built-in's subject may be generated (a schema dump, a lockfile, a migration snapshot), so detection skips only
    // vendored files; a projection of the whole repository, and the rest of discovery, skip generated ones too.
    let subjects: Vec<String> = listed.iter().filter(|file| !vendored.contains(*file)).cloned().collect();
    let files: Vec<String> = listed.iter().filter(|file| !marked.contains(*file)).cloned().collect();
    // A scaffolding template's files describe projects that don't exist yet, whichever list detection reads.
    let subjects = templates::without(&crate::project::directory(root), subjects);
    let files = templates::without(&crate::project::directory(root), files);
    let definitions = authored(runner, root)?;
    let authored: Vec<&Value> = definitions.iter().collect();
    // What each revision a sweep or comparison reads installs, rather than what the working tree has installed.
    let committed = committed::Committed::head(runner, root);
    let mut specific = Vec::new();
    let mut general = Vec::new();
    for descriptor in extractors::catalog()["extractors"].as_array().into_iter().flatten() {
        let patterns = descriptor["detects"].as_array().cloned().unwrap_or_default();
        if patterns.is_empty() {
            continue;
        }
        let matchers = patterns
            .iter()
            .map(|pattern| Ok((pattern.as_str().unwrap_or_default(), glob(pattern.as_str().unwrap_or_default())?)))
            .collect::<Result<Vec<_>>>()?;
        // Every file any pattern matches, each under the first pattern that matched.
        let detectable = vendored::detectable(generic(&patterns), &files, &subjects);
        let matched: Vec<(&str, &String)> = detectable
            .iter()
            .filter_map(|file| {
                matchers
                    .iter()
                    .find(|(_, matcher)| matcher.is_match(file))
                    .map(|(pattern, _)| (*pattern, file))
            })
            .collect();
        let matched = tetragon::policies(descriptor["id"].as_str().unwrap_or_default(), root, matched);
        let (matched, same_api) = openapi::documents(descriptor["id"].as_str().unwrap_or_default(), root, matched);
        let matched = aspire::app_hosts(descriptor["id"].as_str().unwrap_or_default(), root, matched);
        let matched = efcore::contexts(descriptor["id"].as_str().unwrap_or_default(), root, matched);
        let matched = jpa::entities(descriptor["id"].as_str().unwrap_or_default(), root, matched);
        let matched = elixir::sources(descriptor["id"].as_str().unwrap_or_default(), root, matched);
        let matched = spring::applications(descriptor["id"].as_str().unwrap_or_default(), root, detectable, matched);
        let Some((pattern, _)) = matched.first() else {
            continue;
        };
        let id = descriptor["id"].as_str().unwrap_or_default();
        if evidence::lacking(id, root, &files, &matched) {
            continue;
        }
        if id == typescript::EXTRACTOR {
            specific.extend(typescript::candidates(
                root,
                descriptor,
                &files,
                &every,
                &committed,
                &authored,
                pattern,
                matched.len(),
            ));
            continue;
        }
        if let Some(input) = extractors::per_file_input(id) {
            let mut found = per_file(descriptor, input, &matched, &authored);
            openapi::note_same_api(&mut found, &same_api);
            scip::locate_roots(root, id, &mut found, &subjects, |file| !vendored.contains(file));
            specific.extend(found);
            continue;
        }
        if let Some(found) = dotnet::candidates(root, descriptor, &matched, &files, &authored)
            .or_else(|| rust::candidates(root, descriptor, &files, &authored))
            .or_else(|| go::candidates(root, descriptor, &matched, &subjects, &authored, runner))
            .or_else(|| lockfiles::candidates(descriptor, &matched, &authored))
            .or_else(|| prisma::candidates(descriptor, root, &files, &matched, &authored))
            .or_else(|| spring::candidates(descriptor, root, &files, &matched, &authored))
            .or_else(|| python::candidates(descriptor, &matched, &authored))
        {
            specific.extend(found);
            continue;
        }
        let matched = go::root_only(id, &matched);
        let mut basis = json!({
            "pattern": pattern,
            "count": matched.len(),
            "examples": matched.iter().take(EXAMPLES).map(|(_, file)| file).collect::<Vec<_>>(),
        });
        let mut definition = descriptor["template"].clone();
        rust::locate_workspace(&mut definition, id, root, &files);
        rust::document_as_docs_rs(&mut definition, id, root);
        aspire::scope(&mut definition, id, root, &files, &matched);
        let adopted = authored.iter().find(|item| item["extractor"] == id || item["id"] == id).copied();
        let mut needs = nestjs::prepare(&mut definition, id, root, &files, &matched, &committed, adopted);
        // Inputs only the project's own files can name, in place of the template's placeholders, or the
        // configuration the proposal needs when they can't.
        let configuration = [
            spring::prepare(&mut definition, id, root, &files, &matched),
            django::prepare(
                &mut definition,
                id,
                root,
                &django::Listing {
                    files: &files,
                    subjects: &subjects,
                    every: &every,
                },
            ),
            jpa::prepare(&mut definition, id, root, &files),
            terraform::prepare(&mut definition, id, root, &files),
            azure::prepare(&mut definition, id, root, &matched),
            nuget::prepare(&definition, id, root, &every),
        ]
        .concat();
        if !configuration.is_empty() {
            needs.get_or_insert_with(Vec::new).extend(configuration);
        }
        if generic(&patterns) && !marked.is_empty() {
            basis["skipped"] = json!(marked.len());
            if descriptor["inputs"].get("exclude").is_some() && !exclusions.is_empty() {
                definition["inputs"]["exclude"] = json!(exclusions);
            }
        }
        let adopted = adopted.and_then(|item| item["id"].as_str());
        let mut candidate = candidate(descriptor, id, basis, adopted, definition);
        if let Some(needs) = needs {
            candidate["needs"] = json!(needs);
        }
        if generic(&patterns) {
            general.push(candidate);
        } else {
            specific.push(candidate);
        }
    }
    specific.extend(general);
    django::named(
        &mut specific,
        ids,
        root,
        &django::Listing {
            files: &files,
            subjects: &subjects,
            every: &every,
        },
    );
    let mut specific = ids::usable(specific);
    // Each proposal guessed adoption its own way (some by extractor alone); count them all by what they read.
    named::recount(&mut specific, &definitions);
    django::prefer_migrations(&mut specific, ids, &subjects);
    needs::toolchains(root, &mut specific);
    steps::scope(root, &mut specific);
    timeouts::annotate(&mut specific, &definitions);
    hint(&mut specific);
    Ok(specific)
}

/// Writes each candidate's relevance hints into its definition: its built-in extractor's default for the inputs
/// discovery chose, the concrete files that likely change it, for a sweep to sample by and its author to tune. A
/// candidate scoped by `execution.scope` is sampled by that, and one whose extractor may read any file gets none.
fn hint(candidates: &mut [Value]) {
    for candidate in candidates {
        let definition = &mut candidate["definition"];
        if definition.get("relevance").is_some() || crate::runtime::definition_scope(definition).is_some() {
            continue;
        }
        // Hints a definition can't hold (more than it takes, or a path that isn't a glob) are left to the default.
        let hints = json!(extractors::relevance(definition));
        if crate::artifact::relevance_hints(&hints).is_ok() {
            definition["relevance"] = hints;
        }
    }
}

fn candidate(descriptor: &Value, id: &str, basis: Value, adopted: Option<&str>, definition: Value) -> Value {
    json!({
        "id": id,
        "title": definition.get("title").unwrap_or(&descriptor["title"]),
        "description": descriptor["description"],
        "extractor": descriptor["id"],
        "schema": descriptor["schema"],
        "renderer": descriptor["renderer"],
        "requiresTrust": extractors::requires_trust(&definition),
        "basis": basis,
        "adopted": adopted,
        "definition": definition,
    })
}

/// One candidate per matched file for an extractor that reads one file named
/// by `input`: `<extractor>-<file stem>`, with the input set to the file.
fn per_file(descriptor: &Value, input: &str, matched: &[(&str, &String)], authored: &[&Value]) -> Vec<Value> {
    let extractor = descriptor["id"].as_str().unwrap_or_default();
    let mut seen = std::collections::BTreeSet::new();
    matched
        .iter()
        .map(|(pattern, file)| {
            let name = file.rsplit('/').next().unwrap_or(file);
            let stem = name.split_once('.').map_or(name, |(stem, _)| stem);
            // The file's stem, else its name, else its path, else its path numbered: never an ID already given.
            let id = [slug(stem), slug(name), slug(file)]
                .into_iter()
                .chain((2..).map(|number| format!("{}-{number}", slug(file))))
                .map(|suffix| format!("{extractor}-{suffix}"))
                .find(|id| seen.insert(id.clone()))
                .unwrap_or_default();
            let mut definition = descriptor["template"].clone();
            definition["id"] = json!(id);
            definition["title"] = json!(format!("{}: {name}", descriptor["title"].as_str().unwrap_or(extractor)));
            definition["inputs"] = json!({input: file});
            let adopted = authored
                .iter()
                .find(|item| item["id"] == id.as_str() || (item["extractor"] == extractor && item["inputs"][input] == file.as_str()))
                .and_then(|item| item["id"].as_str());
            let basis = json!({"pattern": pattern, "count": 1, "examples": [file], "file": file});
            candidate(descriptor, &id, basis, adopted, definition)
        })
        .collect()
}

/// A projection ID segment for a name: lowercase letters, digits and `-`.
fn slug(name: &str) -> String {
    let slug: String = name
        .to_ascii_lowercase()
        .chars()
        .map(|character| if character.is_ascii_alphanumeric() { character } else { '-' })
        .collect();
    let slug = slug.trim_matches('-');
    if slug.is_empty() { "file".to_owned() } else { slug.to_owned() }
}

/// A candidate's basis in words: "found `packages/a/package.json` and 3 more".
pub fn basis_text(candidate: &Value) -> String {
    let basis = &candidate["basis"];
    let count = basis["count"].as_u64().unwrap_or(0);
    let examples: Vec<&str> = basis["examples"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    if basis["pattern"] == "*" || basis["pattern"] == "**/*" {
        return match basis["skipped"].as_u64() {
            Some(skipped) => format!("{count} files in the repository, skipping {skipped} vendored or generated"),
            None => format!("{count} files in the repository"),
        };
    }
    let first = examples.first().copied().unwrap_or_default();
    match count {
        0 | 1 => format!("found `{first}`"),
        _ => format!(
            "found `{first}` and {} more matching `{}`",
            count - 1,
            basis["pattern"].as_str().unwrap_or_default()
        ),
    }
}

/// The candidates as text, for the terminal.
pub fn text(candidates: &[Value]) -> String {
    if candidates.is_empty() {
        return "No built-in projection applies to this repository. Build one for it: projections init <id> (projections help authoring).\n".to_owned();
    }
    let width = candidates
        .iter()
        .filter_map(|candidate| candidate["id"].as_str())
        .map(str::len)
        .max()
        .unwrap_or(0);
    let mut text = String::from("Projections that apply to this repository:\n");
    // Per-file candidates beyond the first few, by extractor.
    let mut shown = std::collections::BTreeMap::<&str, usize>::new();
    let mut hidden = std::collections::BTreeMap::<&str, usize>::new();
    for candidate in candidates {
        if candidate["basis"]["file"].is_string() {
            let extractor = candidate["extractor"].as_str().unwrap_or_default();
            let count = shown.entry(extractor).or_default();
            *count += 1;
            if *count > PER_FILE_SHOWN {
                *hidden.entry(extractor).or_default() += 1;
                continue;
            }
        }
        let mut notes = Vec::new();
        if let Some(adopted) = candidate["adopted"].as_str() {
            notes.push(format!("adopted as {adopted}"));
        }
        notes.extend(
            candidate["basis"]["packages"]
                .as_array()
                .map(|packages| format!("{} packages in one picture", packages.len())),
        );
        notes.extend(openapi::same_api_note(candidate));
        notes.extend(needs::trust_note(candidate));
        notes.extend(timeouts::note(candidate));
        for need in candidate["needs"].as_array().into_iter().flatten() {
            notes.push(format!(
                "needs {}: {}",
                match need["kind"].as_str() {
                    Some("install") => "an install",
                    Some("build") => "a build",
                    Some("environment") => "an environment",
                    _ => "configuration",
                },
                need["message"].as_str().unwrap_or_default()
            ));
        }
        text.push_str(&format!(
            "  {:width$}  {}: {}{}\n",
            candidate["id"].as_str().unwrap_or_default(),
            candidate["title"].as_str().unwrap_or_default(),
            basis_text(candidate),
            if notes.is_empty() {
                String::new()
            } else {
                format!(" ({})", notes.join("; "))
            },
        ));
    }
    for (extractor, count) in hidden {
        text.push_str(&format!(
            "  …and {count} more {extractor} candidates, one per project or file: projections explore --list --json lists them\n"
        ));
    }
    text.push_str(&cap::hint(candidates));
    text.push_str("\nTry them on recent changes: projections explore --sweep. Keep the useful ones: projections adopt <id>...\n");
    text
}

/// The trial definitions for `candidates` that aren't adopted yet, each valid: an invalid one is left out rather than
/// failing the others.
pub fn trials(candidates: &[Value]) -> Vec<Value> {
    candidates
        .iter()
        .filter(|candidate| candidate["adopted"].is_null())
        .map(|candidate| candidate["definition"].clone())
        .filter(|definition| crate::artifact::validate_definition(definition).is_ok())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tests_fixtures_and_projections_files_are_ignored() {
        assert!(ignored("tests/fixtures/main.tf"));
        assert!(ignored("crates/x/tests/main.tf"));
        assert!(ignored(".github/projections/map/renderer/tsconfig.json"));
        assert!(!ignored("infra/main.tf"));
        assert!(!ignored("contest/main.tf"));
    }

    #[test]
    fn a_committed_scip_index_is_proposed_to_be_read_not_indexed_again() {
        let catalog = extractors::catalog();
        let descriptor = catalog["extractors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|descriptor| descriptor["id"] == "scip-file-references")
            .unwrap();
        let input = extractors::per_file_input("scip-file-references").unwrap();
        let root = tempfile::tempdir().unwrap();
        // An index of src/app.ts, src/lib.ts and src/main.ts, committed beside them in a package.
        let fixture =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../extractors/scip-file-references/tests/fixtures/scip-typescript/index.scip");
        std::fs::create_dir_all(root.path().join("packages/web")).unwrap();
        std::fs::copy(fixture, root.path().join("packages/web/index.scip")).unwrap();
        let files: Vec<String> = ["index.scip", "src/app.ts", "src/lib.ts", "src/main.ts"]
            .iter()
            .map(|file| format!("packages/web/{file}"))
            .collect();
        let index = "packages/web/index.scip".to_owned();
        let mut found = per_file(descriptor, input, &[("**/*.scip", &index)], &[]);
        scip::locate_roots(root.path(), "scip-file-references", &mut found, &files, |_| true);
        assert_eq!(found[0]["id"], "scip-file-references-index");
        assert_eq!(
            found[0]["definition"]["inputs"],
            json!({"index": "packages/web/index.scip", "root": "packages/web"})
        );
        assert_eq!(found[0]["requiresTrust"], false);
        assert!(found[0].get("needs").is_none(), "{}", found[0]);
        // Documents that aren't under the index's directory or any above it: the root is the user's to set.
        let mut found = per_file(descriptor, input, &[("**/*.scip", &index)], &[]);
        scip::locate_roots(root.path(), "scip-file-references", &mut found, &files[..1], |_| true);
        assert_eq!(found[0]["needs"][0]["kind"], "configuration");
        assert!(found[0]["definition"]["inputs"].get("root").is_none());
    }

    #[test]
    fn proposals_carry_their_extractors_relevance_hints_for_their_own_inputs() {
        let mut candidates = vec![
            json!({"definition": {"id": "go", "extractor": "go-dependencies", "inputs": {"module": "services/api"}}}),
            json!({"definition": {"id": "rails", "extractor": "rails-schema", "renderer": "database", "inputs": {"schema": "db/schema.rb"}}}),
            // Scoped, it is sampled by its scope; hinted already, it keeps its own; reading anything, it gets none.
            json!({"definition": {"id": "scoped", "extractor": "go-dependencies", "execution": {"scope": ["go.mod"]}}}),
            json!({"definition": {"id": "tuned", "extractor": "go-dependencies", "relevance": ["go.*"]}}),
            json!({"definition": {"id": "map", "extractor": "repository-map"}}),
        ];
        hint(&mut candidates);
        let relevance: Vec<&Value> = candidates.iter().map(|candidate| &candidate["definition"]["relevance"]).collect();
        assert_eq!(relevance[0], &json!(["services/api/go.mod"]));
        assert_eq!(
            relevance[1],
            &json!(["db/schema.rb", "config/application.rb", "config/initializers/inflections.rb"])
        );
        assert_eq!(relevance[2], &Value::Null);
        assert_eq!(relevance[3], &json!(["go.*"]));
        assert_eq!(relevance[4], &Value::Null);
        assert!(
            crate::artifact::validate_definition(&candidates[1]["definition"].clone())
                .is_ok_and(|valid| valid["relevance"] == *relevance[1])
        );
        // Globs relative to the project, leaving a nested one only by leading `../`.
        let valid = |hints: Value| crate::artifact::relevance_hints(&hints).is_ok();
        assert!(valid(json!(["../shared/**", "app/{models,views}/*.rb"])));
        for invalid in [
            json!([]),
            json!(["/etc"]),
            json!(["a/../b"]),
            json!(["./a"]),
            json!(["a//b"]),
            json!(["a", "a"]),
            json!(["a["]),
        ] {
            assert!(!valid(invalid.clone()), "{invalid}");
        }
    }

    #[test]
    fn globs_match_segments_and_any_depth() {
        let any = glob("**/*.prisma").unwrap();
        assert!(any.is_match("schema.prisma"));
        assert!(any.is_match("db/prisma/schema.prisma"));
        assert!(!any.is_match("schema.prisma.bak"));
        let workflows = glob(".github/workflows/*.yml").unwrap();
        assert!(workflows.is_match(".github/workflows/ci.yml"));
        assert!(!workflows.is_match(".github/workflows/nested/ci.yml"));
        assert!(glob("package.json").unwrap().is_match("package.json"));
        assert!(!glob("package.json").unwrap().is_match("packages/a/package.json"));
    }
}
