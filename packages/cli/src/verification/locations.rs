//! Where a structural rule's violation is in the code: the first repository
//! file the extraction's evidence cites for the items the violation names (its
//! relationships, then its entities, in the order it lists them), with the
//! line when the evidence records one. `projections enforce`'s
//! text, its SARIF and the projection step's annotations all read this one
//! location, which [`add`] writes into the verification document as each
//! violation's `location`.
//!
//! Evidence `source`s are paths relative to the definition's project (an
//! extractor runs there), so they are joined to it. Not every `source` is a
//! file (the Django extractor's are model labels such as `app.Author`), so a
//! source that doesn't resolve to a regular file of the revision is passed
//! over: the caller's `resolve` says which file a path (`.`, `..` and
//! symlinks in it) is, if any, as the file system would resolve it.

use serde_json::{Map, Value, json};
use std::collections::HashMap;

/// Whether `source` names something other than a relative path: a URL or
/// other scheme (`https:`, `file:`, a Windows drive's `C:`) or an absolute path.
fn is_absolute_or_url(source: &str) -> bool {
    let scheme = source.split_once(':').is_some_and(|(scheme, _)| {
        scheme.chars().next().is_some_and(|first| first.is_ascii_alphabetic())
            && scheme
                .chars()
                .all(|character| character.is_ascii_alphanumeric() || "+.-".contains(character))
    });
    scheme || source.starts_with(['/', '\\'])
}

/// The paths an evidence `source` may name, relative to the repository's
/// root, in the order to try them: as written, then with `\` as a separator
/// (an extractor on Windows may write one), each joined to the project
/// `project` as written, so its `..` resolve after its symlinks. None when it
/// is absolute or a URL.
pub fn candidates(project: &str, source: &str) -> Vec<String> {
    if source.contains('\0') || is_absolute_or_url(source) {
        return Vec::new();
    }
    let joined = |written: &str| match project {
        "" => written.to_owned(),
        project => format!("{project}/{written}"),
    };
    let slashed = projections_extractor_sdk::exported_path(source);
    let mut paths = vec![joined(source)];
    if slashed != source {
        paths.push(joined(&slashed));
    }
    paths
}

/// The 1-based line the evidence records, when it records one.
fn line(evidence: &Value) -> Option<u64> {
    evidence["location"]["line"].as_u64().filter(|line| *line > 0)
}

/// Finds violations' locations in one extraction, its items indexed once.
pub struct Locator<'a> {
    items: HashMap<&'a str, &'a Value>,
    project: &'a str,
}

impl<'a> Locator<'a> {
    /// `extraction` is the extraction itself (an extraction document's
    /// `extraction`); `project` the definition's project, repository-relative.
    pub fn new(extraction: &'a Value, project: &'a str) -> Self {
        let items = ["relationships", "entities"]
            .into_iter()
            .flat_map(|collection| extraction[collection].as_array().into_iter().flatten())
            .filter_map(|item| Some((item["id"].as_str()?, item)))
            .collect();
        Self { items, project }
    }

    /// A violation's location (`{path, line?}`), or none when no item
    /// it names cites a file. `resolve` turns a repository-relative path into
    /// the regular file it is, symlinks followed, or none.
    pub fn locate(&self, violation: &Value, resolve: &mut impl FnMut(&str) -> Option<String>) -> Option<Value> {
        let evidence = &violation["evidence"];
        let named = ["relationships", "entities"]
            .into_iter()
            .flat_map(|collection| evidence[collection].as_array().into_iter().flatten())
            .filter_map(Value::as_str);
        for id in named {
            let Some(item) = self.items.get(id) else { continue };
            for cited in item["evidence"].as_array().into_iter().flatten() {
                let Some(source) = cited["source"].as_str() else { continue };
                let Some(path) = candidates(self.project, source).iter().find_map(|path| resolve(path)) else {
                    continue;
                };
                let mut location = Map::new();
                location.insert("path".into(), json!(path));
                if let Some(line) = line(cited) {
                    location.insert("line".into(), json!(line));
                }
                return Some(Value::Object(location));
            }
        }
        None
    }
}

/// Writes each violation's location into a verification document, from the
/// extraction document it judged. A violation whose items cite no file gets
/// none; its place is its rule's, in the rules file.
pub fn add(document: &Value, verification: &mut Value, project: &str, mut resolve: impl FnMut(&str) -> Option<String>) {
    let locator = Locator::new(&document["extraction"], project);
    let results = verification["results"].as_array_mut().into_iter().flatten();
    for violation in results.flat_map(|result| result["violations"].as_array_mut().into_iter().flatten()) {
        if let Some(location) = locator.locate(violation, &mut resolve) {
            violation["location"] = location;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn extraction() -> Value {
        json!({
            "entities": [
                {"id": "app.Author", "evidence": [{"kind": "model", "source": "app.Author"}]},
                {"id": "ui", "evidence": [{"kind": "manifest", "source": "ui/package.json", "location": {"line": 3, "column": 5}}]},
                {"id": "db", "evidence": [{"kind": "manifest", "source": "db/package.json"}]},
            ],
            "relationships": [
                {"id": "ui->db", "evidence": [
                    {"kind": "url", "source": "https://example.com/ui.ts"},
                    {"kind": "import", "source": "../outside.ts"},
                    {"kind": "import", "source": "ui/src/db.ts", "location": {"line": 12}},
                ]},
            ],
        })
    }

    /// A revision's files, resolving paths lexically (it has no symlinks).
    fn files(path: &str) -> Option<String> {
        let path = projections_extractor_sdk::project_path("", path).ok()?;
        ["web/ui/package.json", "web/db/package.json", "web/ui/src/db.ts", "outside.ts"]
            .contains(&path.as_str())
            .then_some(path)
    }

    fn violation(entities: &[&str], relationships: &[&str]) -> Value {
        json!({"message": "m", "evidence": {"entities": entities, "relationships": relationships}})
    }

    #[test]
    fn a_violation_is_where_its_relationships_evidence_is_then_its_entities() {
        let extraction = extraction();
        let locator = Locator::new(&extraction, "web");
        // A URL is passed over; `../outside.ts` leaves the project for the repository's root, which is still the repository.
        assert_eq!(
            locator.locate(&violation(&["ui"], &["ui->db"]), &mut files),
            Some(json!({"path": "outside.ts"}))
        );
        let without_outside = |path: &str| files(path).filter(|path| path != "outside.ts");
        assert_eq!(
            locator.locate(&violation(&["ui"], &["ui->db"]), &mut { without_outside }),
            Some(json!({"path": "web/ui/src/db.ts", "line": 12}))
        );
        assert_eq!(
            locator.locate(&violation(&["ui"], &[]), &mut files),
            Some(json!({"path": "web/ui/package.json", "line": 3}))
        );
    }

    #[test]
    fn evidence_that_names_no_file_of_the_revision_has_no_location() {
        let extraction = extraction();
        let locator = Locator::new(&extraction, "web");
        assert_eq!(locator.locate(&violation(&["app.Author"], &[]), &mut files), None);
        assert_eq!(locator.locate(&violation(&["missing"], &[]), &mut files), None);
        assert_eq!(locator.locate(&violation(&["db"], &[]), &mut |_: &str| None), None);
    }

    #[test]
    fn sources_are_relative_paths_joined_to_the_project_as_written() {
        assert_eq!(candidates("", "./src/a.rs"), ["./src/a.rs"]);
        // `..` is left for resolving, after the symlinks before it.
        assert_eq!(candidates("web", "../src/a.rs"), ["web/../src/a.rs"]);
        assert!(candidates("", "/etc/passwd").is_empty());
        assert!(candidates("", "C:\\src\\a.rs").is_empty());
        assert!(candidates("", "file:src/a.rs").is_empty());
        // A Windows extractor's separators: tried after the path as written, which on Unix may name a file.
        assert_eq!(candidates("web", "src\\a.rs"), ["web/src\\a.rs", "web/src/a.rs"]);
    }

    #[test]
    fn add_writes_each_located_violation() {
        let document = json!({"extraction": extraction()});
        let mut verification = json!({"results": [{"violations": [violation(&["db"], &[]), violation(&["app.Author"], &[])]}]});
        add(&document, &mut verification, "web", files);
        assert_eq!(
            verification["results"][0]["violations"][0]["location"],
            json!({"path": "web/db/package.json"})
        );
        assert!(verification["results"][0]["violations"][1].get("location").is_none());
    }
}
