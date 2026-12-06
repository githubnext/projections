//! `prisma-schema` proposals name the schema they read. Without `inputs.schema` the extractor merges every `.prisma`
//! file in the repository into one schema, so a monorepo with another, independent schema (an example app's, its own
//! `datasource`) fails on every revision. Each proposal reads one schema: a folder a `package.json` names
//! (`"prisma": {"schema": …}`), else a folder of `.prisma` files around one that declares a `datasource`, else that
//! file alone. Several independent schemas are each proposed on their own.

use serde_json::{Value, json};
use std::path::Path;

use super::{candidate, slug};

pub(super) const EXTRACTOR: &str = "prisma-schema";

/// One schema: the file or folder `inputs.schema` names, and the detected `.prisma` files it holds.
#[derive(Debug, PartialEq)]
struct Schema {
    path: String,
    files: Vec<String>,
}

/// The proposals for the detected `.prisma` files `matched` (pattern, file), one per schema; `None` for another
/// extractor, or when no file declares a datasource and no `package.json` names a schema (the extractor's own
/// proposal then reads them all, as before).
pub(super) fn candidates(
    descriptor: &Value,
    root: &Path,
    files: &[String],
    matched: &[(&str, &String)],
    authored: &[&Value],
) -> Option<Vec<Value>> {
    if descriptor["id"] != EXTRACTOR {
        return None;
    }
    let detected: Vec<&String> = matched.iter().map(|(_, file)| *file).collect();
    let schemas = schemas(&detected, &named(root, files), |file| {
        std::fs::read_to_string(root.join(file)).is_ok_and(|source| declares_datasource(&source))
    });
    if schemas.is_empty() {
        return None;
    }
    let pattern = matched.first().map_or("**/*.prisma", |(pattern, _)| *pattern);
    let several = schemas.len() > 1;
    let mut seen = std::collections::BTreeSet::new();
    let names: Vec<&str> = schemas.iter().map(|schema| name(directory(&schema.path))).collect();
    Some(
        schemas
            .iter()
            .map(|schema| {
                // A folder name two schemas share is no name for either: those take their parent's too.
                let shared = names.iter().filter(|other| **other == name(directory(&schema.path))).count() > 1;
                let id = if several {
                    id(&schema.path, shared, &mut seen)
                } else {
                    EXTRACTOR.to_owned()
                };
                let mut definition = descriptor["template"].clone();
                definition["id"] = json!(id);
                if several {
                    definition["title"] = json!(format!("{}: {}", descriptor["title"].as_str().unwrap_or(EXTRACTOR), schema.path));
                }
                definition["inputs"] = json!({"schema": schema.path});
                let adopted = authored
                    .iter()
                    .find(|item| {
                        item["id"] == id.as_str()
                            || (item["extractor"] == EXTRACTOR
                                && (item["inputs"]["schema"] == schema.path.as_str()
                                    || (!several && item["inputs"].get("schema").is_none())))
                    })
                    .and_then(|item| item["id"].as_str());
                let basis = json!({
                    "pattern": pattern,
                    "count": schema.files.len(),
                    "examples": schema.files.iter().take(super::EXAMPLES).collect::<Vec<_>>(),
                    "file": schema.files[0],
                });
                candidate(descriptor, &id, basis, adopted, definition)
            })
            .collect(),
    )
}

/// The folder a schema path is: itself, or a schema file's.
fn directory(path: &str) -> &str {
    if path.ends_with(".prisma") {
        path.rsplit_once('/').map_or("", |(directory, _)| directory)
    } else {
        path
    }
}

/// A folder's own name.
fn name(directory: &str) -> &str {
    directory.rsplit('/').next().unwrap_or(directory)
}

/// `prisma-schema-<folder>`: the schema's folder, or its file's, by name (with its parent's when `shared`), else by
/// path, else numbered.
fn id(path: &str, shared: bool, seen: &mut std::collections::BTreeSet<String>) -> String {
    let directory = directory(path);
    let parent = directory
        .rsplit('/')
        .nth(1)
        .map(|parent| slug(&format!("{parent}-{}", name(directory))));
    let own = (!shared).then(|| slug(name(directory)));
    [own, parent, Some(slug(directory))]
        .into_iter()
        .flatten()
        .chain((2..).map(|number| format!("{}-{number}", slug(directory))))
        .map(|suffix| format!("{EXTRACTOR}-{suffix}"))
        .find(|id| seen.insert(id.clone()))
        .unwrap_or_default()
}

/// The schema paths `package.json` files name (`"prisma": {"schema": "…"}`), repository-relative.
fn named(root: &Path, files: &[String]) -> Vec<String> {
    files
        .iter()
        .filter(|file| *file == "package.json" || file.ends_with("/package.json"))
        .filter_map(|manifest| {
            let text = std::fs::read_to_string(root.join(manifest)).ok()?;
            let value: Value = serde_json::from_str(&text).ok()?;
            let schema = value["prisma"]["schema"].as_str()?;
            let directory = manifest.strip_suffix("package.json")?;
            projections_extractor_sdk::repository_path(&format!("{directory}{schema}")).ok()
        })
        .collect()
}

/// The schemas among `detected` `.prisma` files: each path a manifest names, then each file declaring a datasource
/// (with the other files of its folder when it has more), each file in one schema at most.
fn schemas(detected: &[&String], named: &[String], declares: impl Fn(&str) -> bool) -> Vec<Schema> {
    let under = |file: &str, folder: &str| file.starts_with(&format!("{folder}/"));
    let mut found: Vec<Schema> = Vec::new();
    let claimed = |found: &[Schema], file: &str| found.iter().any(|schema| schema.files.iter().any(|other| other == file));
    for path in named {
        let path = path.trim_end_matches('/');
        let files: Vec<String> = detected
            .iter()
            .filter(|file| file.as_str() == path || under(file, path))
            .map(|file| (*file).clone())
            .collect();
        if !files.is_empty() && !files.iter().any(|file| claimed(&found, file)) {
            found.push(Schema {
                path: path.to_owned(),
                files,
            });
        }
    }
    for file in detected.iter().filter(|file| declares(file)) {
        if claimed(&found, file) {
            continue;
        }
        let folder = file.rsplit_once('/').map_or("", |(folder, _)| folder);
        // Its folder's other files, unless another schema's datasource is there too.
        let neighbours: Vec<String> = detected
            .iter()
            .filter(|other| (folder.is_empty() || under(other, folder)) && !claimed(&found, other))
            .map(|other| (*other).clone())
            .collect();
        let shared = neighbours.iter().any(|other| other != *file && declares(other));
        if folder.is_empty() || shared || neighbours.len() == 1 {
            found.push(Schema {
                path: (*file).clone(),
                files: vec![(*file).clone()],
            });
        } else {
            found.push(Schema {
                path: folder.to_owned(),
                files: neighbours,
            });
        }
    }
    found.sort_by(|a, b| a.path.cmp(&b.path));
    found
}

/// Whether Prisma schema source declares a `datasource` block (`datasource db {`), outside comments.
fn declares_datasource(source: &str) -> bool {
    source.lines().any(|line| {
        let line = line.split("//").next().unwrap_or_default().trim_start();
        line.strip_prefix("datasource")
            .is_some_and(|rest| rest.starts_with(char::is_whitespace))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    fn descriptor() -> Value {
        crate::extractors::catalog()["extractors"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["id"] == EXTRACTOR)
            .unwrap()
            .clone()
    }

    const DATASOURCE: &str = "datasource db {\n  provider = \"postgresql\"\n  url = env(\"DATABASE_URL\")\n}\n";

    /// Proposals for a repository of `files` (path, contents): every `.prisma` file detected.
    fn propose(files: &[(&str, &str)]) -> Vec<Value> {
        let root = tempfile::tempdir().unwrap();
        for (path, contents) in files {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, contents).unwrap();
        }
        let listed: Vec<String> = files.iter().map(|(path, _)| (*path).to_owned()).collect();
        let matched: Vec<(&str, &String)> = listed
            .iter()
            .filter(|file| file.ends_with(".prisma"))
            .map(|file| ("**/*.prisma", file))
            .collect();
        candidates(&descriptor(), root.path(), &listed, &matched, &[]).unwrap_or_default()
    }

    fn read(candidates: &[Value]) -> Vec<(String, String)> {
        candidates
            .iter()
            .map(|candidate| {
                (
                    candidate["id"].as_str().unwrap().to_owned(),
                    candidate["definition"]["inputs"]["schema"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    }

    #[test]
    fn a_proposal_reads_only_the_schema_it_was_proposed_for() {
        // The schema explore found, named, so another .prisma file elsewhere (one explore leaves out) isn't merged in.
        let found = propose(&[("packages/prisma/schema.prisma", DATASOURCE), ("package.json", "{}")]);
        assert_eq!(
            read(&found),
            [("prisma-schema".to_owned(), "packages/prisma/schema.prisma".to_owned())]
        );
        assert_eq!(found[0]["basis"]["examples"], json!(["packages/prisma/schema.prisma"]));
    }

    #[test]
    fn independent_schemas_are_each_proposed_on_their_own() {
        let found = propose(&[
            ("packages/prisma/schema.prisma", DATASOURCE),
            ("apps/example/prisma/schema.prisma", DATASOURCE),
        ]);
        assert_eq!(
            read(&found),
            [
                (
                    "prisma-schema-example-prisma".to_owned(),
                    "apps/example/prisma/schema.prisma".to_owned()
                ),
                (
                    "prisma-schema-packages-prisma".to_owned(),
                    "packages/prisma/schema.prisma".to_owned()
                ),
            ]
        );
        assert_eq!(found[1]["title"], "Prisma schema: packages/prisma/schema.prisma");
    }

    #[test]
    fn a_schema_folder_is_one_schema() {
        // Multi-file schemas: the folder a package.json names, and a folder around the file with the datasource.
        let found = propose(&[
            ("packages/db/package.json", r#"{"prisma": {"schema": "./prisma/schema"}}"#),
            ("packages/db/prisma/schema/main.prisma", DATASOURCE),
            ("packages/db/prisma/schema/user.prisma", "model User {\n  id Int @id\n}\n"),
            (
                "services/billing/schema/base.prisma",
                &format!("// datasource is below\n{DATASOURCE}"),
            ),
            (
                "services/billing/schema/models/invoice.prisma",
                "model Invoice {\n  id Int @id\n}\n",
            ),
        ]);
        assert_eq!(
            read(&found),
            [
                ("prisma-schema-prisma-schema".to_owned(), "packages/db/prisma/schema".to_owned()),
                ("prisma-schema-billing-schema".to_owned(), "services/billing/schema".to_owned()),
            ]
        );
        assert_eq!(found[1]["basis"]["count"], 2);
    }

    #[test]
    fn without_a_datasource_the_extractor_reads_every_file_as_before() {
        assert!(propose(&[("models.prisma", "model User {\n  id Int @id\n}\n")]).is_empty());
        assert!(!declares_datasource("// datasource db {\nmodel A {\n  id Int @id\n}\n"));
        assert!(declares_datasource("  datasource\tdb {\n"));
    }
}
