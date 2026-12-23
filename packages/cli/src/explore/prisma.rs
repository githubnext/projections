//! `prisma-schema` proposals name the schema they read. Without `inputs.schema` the extractor merges every `.prisma`
//! file in the repository into one schema, so a monorepo with another, independent schema (an example app's, its own
//! `datasource`) fails on every revision. Each proposal reads one schema: a path a `package.json` names
//! (`"prisma": {"schema": …}`), else each file that declares a `datasource` with the `.prisma` files nearest it (in its
//! folder or below, unless another datasource is nearer). Several independent schemas are each proposed on their own.

use serde_json::{Value, json};
use std::path::Path;

use super::policies::{Outcome, Policy};
use super::{candidate, slug};

pub(super) const EXTRACTOR: &str = "prisma-schema";

/// Proposed per independent schema ([`candidates`]).
pub(super) const POLICIES: &[Policy] = &[Policy::template(EXTRACTOR).propose(|scan, matched| {
    let found = candidates(scan.descriptor, scan.root, scan.listing.files, &matched, scan.authored);
    Outcome::or_template(found, matched)
})];

/// One schema: the detected `.prisma` files it holds, and its own folder when it is all of that folder's files.
#[derive(Debug, PartialEq)]
struct Schema {
    /// What the proposal names: a file, a folder, or (`None`) its files one by one.
    path: Option<String>,
    files: Vec<String>,
}

impl Schema {
    /// The `inputs` that read it, and only it.
    fn inputs(&self) -> Value {
        match &self.path {
            Some(path) => json!({"schema": path}),
            None => json!({"schemas": self.files}),
        }
    }

    /// The path naming it: its own, else its first file's folder.
    fn shown(&self) -> &str {
        self.path.as_deref().unwrap_or_else(|| directory(&self.files[0]))
    }
}

/// The proposals for the detected `.prisma` files `matched` (pattern, file; project-relative, as `files` are), one per
/// schema; `None` for another extractor, or when no file declares a datasource and no `package.json` names a schema
/// (the extractor's own proposal then reads them all, as before).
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
    let project = crate::project::directory(root);
    let detected: Vec<&String> = matched.iter().map(|(_, file)| *file).collect();
    let mut schemas = schemas(
        &detected,
        &named(&project, files),
        |file| std::fs::read_to_string(project.join(file)).is_ok_and(|source| declares_datasource(&source)),
        |folder| prisma_files(&project, folder),
    );
    let is_prisma_8 = |file: &str| {
        std::fs::read_to_string(project.join(file)).is_ok_and(|source| projections_extractor_catalog::candidacy::is_prisma_8(&source))
    };
    if schemas.is_empty() {
        if !detected.iter().any(|file| is_prisma_8(file)) {
            return None;
        }
        schemas.push(Schema {
            path: None,
            files: detected.iter().map(|file| (*file).clone()).collect(),
        });
    }
    let pattern = matched.first().map_or("**/*.prisma", |(pattern, _)| *pattern);
    let several = schemas.len() > 1;
    let mut seen = std::collections::BTreeSet::new();
    let names: Vec<&str> = schemas.iter().map(|schema| name(directory(schema.shown()))).collect();
    Some(
        schemas
            .iter()
            .map(|schema| {
                // A folder name two schemas share is no name for either: those take their parent's too.
                let shared = names.iter().filter(|other| **other == name(directory(schema.shown()))).count() > 1;
                let id = if several {
                    id(schema.shown(), shared, &mut seen)
                } else {
                    EXTRACTOR.to_owned()
                };
                let supported: Vec<String> = schema.files.iter().filter(|file| !is_prisma_8(file)).cloned().collect();
                if supported.is_empty() {
                    return json!({
                        super::not_proposed::MARK: true,
                        "projection": id,
                        "extractor": EXTRACTOR,
                        "project": schema.shown(),
                        "reason": "Prisma 8 schemas aren't read yet; select a supported Prisma schema instead",
                    });
                }
                let filtered;
                let schema = if supported.len() != schema.files.len() {
                    filtered = Schema {
                        path: (supported.len() == 1).then(|| supported[0].clone()),
                        files: supported,
                    };
                    &filtered
                } else {
                    schema
                };
                let mut definition = descriptor["template"].clone();
                definition["id"] = json!(id);
                if several {
                    definition["title"] = json!(format!("{}: {}", descriptor["title"].as_str().unwrap_or(EXTRACTOR), schema.shown()));
                }
                definition["inputs"] = schema.inputs();
                let adopted = super::named::adopted_among(authored, &id, EXTRACTOR, &definition["inputs"]);
                let basis = json!({
                    "pattern": pattern,
                    "count": schema.files.len(),
                    "examples": schema.files.iter().take(super::EXAMPLES).collect::<Vec<_>>(),
                    "file": schema.files[0],
                });
                candidate(descriptor, &id, basis, adopted.as_str(), definition)
            })
            .collect(),
    )
}

/// What a definition reads, as `prisma-schema` selects it: `inputs.schemas`, else `inputs.schema`, as sorted paths;
/// null when it reads every `.prisma` file.
pub(super) fn target(inputs: &Value) -> Value {
    let selected = match (inputs.get("schemas"), inputs.get("schema")) {
        (Some(Value::Array(several)), _) => several.iter().filter_map(Value::as_str).collect::<Vec<_>>(),
        (Some(Value::String(one)), _) | (None, Some(Value::String(one))) => vec![one.as_str()],
        _ => return Value::Null,
    };
    let mut selected: Vec<String> = selected
        .iter()
        .map(|path| path.trim_start_matches("./").trim_end_matches('/').to_owned())
        .collect();
    selected.sort();
    json!(selected)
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

/// The schema paths `package.json` files name (`"prisma": {"schema": "…"}`), project-relative: relative to the
/// manifest, which may lead up out of its folder, though not out of the project.
fn named(project: &Path, files: &[String]) -> Vec<String> {
    files
        .iter()
        .filter(|file| *file == "package.json" || file.ends_with("/package.json"))
        .filter_map(|manifest| {
            let text = std::fs::read_to_string(project.join(manifest)).ok()?;
            let value: Value = serde_json::from_str(projections_extractor_sdk::without_bom(&text)).ok()?;
            let schema = value["prisma"]["schema"].as_str()?;
            let directory = manifest.strip_suffix("package.json")?.trim_end_matches('/');
            projections_extractor_sdk::project_path(directory, schema)
                .ok()
                .filter(|path| !path.is_empty())
        })
        .collect()
}

/// The schemas among `detected` `.prisma` files: each path a manifest names, then each file declaring a datasource
/// with the files nearest it: those in its folder or below whose nearest datasource it is. A repository with one
/// datasource keeps every other file with it, as the extractor read them all before. A schema of every file of its
/// folder (with no other schema's file inside) is named by the folder; one of a single file by the file; any other by
/// its files.
///
/// `in_folder` lists a folder's `.prisma` files as the extractor reads it, those explore leaves out (an example's,
/// a fixture's) too: a folder that holds one of those isn't this schema's alone.
fn schemas(
    detected: &[&String],
    named: &[String],
    declares: impl Fn(&str) -> bool,
    in_folder: impl Fn(&str) -> Vec<String>,
) -> Vec<Schema> {
    let under = |file: &str, folder: &str| folder.is_empty() || file.starts_with(&format!("{folder}/"));
    let mut found: Vec<Schema> = Vec::new();
    let mut claimed: std::collections::BTreeSet<&str> = std::collections::BTreeSet::new();
    for path in named {
        let files: Vec<&String> = detected
            .iter()
            .copied()
            .filter(|file| file.as_str() == path || under(file, path))
            .collect();
        if files.is_empty() || files.iter().any(|file| claimed.contains(file.as_str())) {
            continue;
        }
        claimed.extend(files.iter().map(|file| file.as_str()));
        let mut files: Vec<String> = files.into_iter().cloned().collect();
        files.sort();
        found.push(Schema {
            path: Some(path.clone()),
            files,
        });
    }
    let rest: Vec<&String> = detected.iter().copied().filter(|file| !claimed.contains(file.as_str())).collect();
    let datasources: Vec<&String> = rest.iter().copied().filter(|file| declares(file)).collect();
    // A file's datasource: the one whose folder holds it most nearly; the only one, when the repository has one.
    let owner = |file: &str| -> Option<&String> {
        if datasources.len() == 1 {
            return datasources.first().copied();
        }
        datasources
            .iter()
            .copied()
            .filter(|datasource| under(file, directory(datasource)))
            .max_by_key(|datasource| directory(datasource).len())
    };
    for datasource in &datasources {
        let mut files: Vec<String> = rest
            .iter()
            .filter(|file| *file == datasource || (!datasources.contains(file) && owner(file) == Some(*datasource)))
            .map(|file| (*file).clone())
            .collect();
        files.sort();
        let folder = directory(datasource);
        // Its folder names it only when the folder holds just its files: no other schema's, which reading the folder
        // would merge in again.
        let whole = !folder.is_empty() && files.iter().all(|file| under(file, folder)) && {
            let mut all = in_folder(folder);
            all.sort();
            all == files
        };
        let path = match files.len() {
            1 => Some((*datasource).clone()),
            _ if whole => Some(folder.to_owned()),
            _ => None,
        };
        found.push(Schema { path, files });
    }
    found.sort_by(|a, b| a.shown().cmp(b.shown()));
    found
}

/// The `.prisma` files in `folder` (project-relative) and below, as the working tree has them; dependencies'
/// `node_modules` aside.
fn prisma_files(project: &Path, folder: &str) -> Vec<String> {
    let mut found = Vec::new();
    let mut pending = vec![folder.to_owned()];
    while let Some(directory) = pending.pop() {
        let Ok(entries) = std::fs::read_dir(project.join(&directory)) else {
            continue;
        };
        for entry in entries.flatten() {
            let name = entry.file_name().to_string_lossy().into_owned();
            let path = format!("{directory}/{name}");
            match entry.file_type() {
                Ok(kind) if kind.is_dir() && name != "node_modules" && name != ".git" => pending.push(path),
                Ok(kind) if kind.is_file() && name.ends_with(".prisma") => found.push(path),
                _ => (),
            }
        }
    }
    found
}

/// Whether Prisma schema source declares a `datasource` block (`datasource db {`), outside comments: not a model's
/// field named `datasource`.
fn declares_datasource(source: &str) -> bool {
    source.trim_start_matches('\u{feff}').lines().any(|line| {
        let line = line.split("//").next().unwrap_or_default().trim();
        let mut words = line.split_whitespace();
        words.next() == Some("datasource")
            && words.next().is_some_and(|name| {
                let name = name.trim_end_matches('{');
                !name.is_empty() && name.chars().all(|character| character.is_ascii_alphanumeric() || character == '_')
            })
            && line.ends_with('{')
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

    /// Each proposal's ID and what it reads: its `inputs.schema`, or its `inputs.schemas` joined with commas.
    fn read(candidates: &[Value]) -> Vec<(String, String)> {
        candidates
            .iter()
            .map(|candidate| {
                let inputs = &candidate["definition"]["inputs"];
                let read = inputs["schema"].as_str().map_or_else(
                    || {
                        inputs["schemas"]
                            .as_array()
                            .unwrap()
                            .iter()
                            .map(|file| file.as_str().unwrap())
                            .collect::<Vec<_>>()
                            .join(",")
                    },
                    str::to_owned,
                );
                (candidate["id"].as_str().unwrap().to_owned(), read)
            })
            .collect()
    }

    const MODEL: &str = "model User {\n  id Int @id\n}\n";

    #[test]
    fn prisma_8_schemas_are_not_proposed() {
        let found = propose(&[("contract.prisma", "// use prisma-8\ncapabilities { +postgres18 }\n")]);
        let (candidates, not_proposed) = super::super::not_proposed::split(found);
        assert!(candidates.is_empty());
        assert_eq!(not_proposed.len(), 1);
        assert_eq!(not_proposed[0]["projection"], "prisma-schema");
        assert!(
            not_proposed[0]["reason"]
                .as_str()
                .unwrap()
                .contains("Prisma 8 schemas aren't read yet")
        );
    }

    #[test]
    fn mixed_prisma_schemas_only_propose_supported_files() {
        let found = propose(&[
            ("package.json", r#"{"prisma":{"schema":"db"}}"#),
            ("db/base.prisma", DATASOURCE),
            ("db/models.prisma", MODEL),
            ("db/contract.prisma", "// use prisma-8\ncapabilities { +postgres18 }\n"),
        ]);
        assert_eq!(
            read(&found),
            [("prisma-schema".to_owned(), "db/base.prisma,db/models.prisma".to_owned())]
        );
        assert_eq!(found[0]["basis"]["count"], 2);
        assert_eq!(found[0]["basis"]["examples"], json!(["db/base.prisma", "db/models.prisma"]));

        // Even without a datasource or manifest, the fallback must not read all files.
        let found = propose(&[
            ("model.prisma", MODEL),
            ("contract.prisma", "// use prisma-8\ncapabilities { +postgres18 }\n"),
        ]);
        assert_eq!(read(&found), [("prisma-schema".to_owned(), "model.prisma".to_owned())]);
    }

    #[test]
    fn a_folder_names_a_schema_only_when_it_holds_no_other() {
        // An example's schema inside the main one's folder: the main one is named by its files, so neither merges in.
        let found = propose(&[
            ("db/schema.prisma", DATASOURCE),
            ("db/models.prisma", MODEL),
            ("db/example/schema.prisma", DATASOURCE),
        ]);
        assert_eq!(
            read(&found),
            [
                ("prisma-schema-db".to_owned(), "db/models.prisma,db/schema.prisma".to_owned()),
                ("prisma-schema-example".to_owned(), "db/example/schema.prisma".to_owned()),
            ]
        );
        // Nor merges in a schema explore leaves out (an example's), which the extractor would read in the folder.
        let root = tempfile::tempdir().unwrap();
        for (path, contents) in [
            ("db/schema.prisma", DATASOURCE),
            ("db/models.prisma", MODEL),
            ("db/examples/schema.prisma", DATASOURCE),
        ] {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, contents).unwrap();
        }
        let listed = ["db/models.prisma".to_owned(), "db/schema.prisma".to_owned()];
        let matched: Vec<(&str, &String)> = listed.iter().map(|file| ("**/*.prisma", file)).collect();
        let found = candidates(&descriptor(), root.path(), &listed, &matched, &[]).unwrap();
        assert_eq!(
            read(&found),
            [("prisma-schema".to_owned(), "db/models.prisma,db/schema.prisma".to_owned())]
        );
        // At the root, its companions stay with it.
        let found = propose(&[("base.prisma", DATASOURCE), ("models.prisma", MODEL)]);
        assert_eq!(read(&found), [("prisma-schema".to_owned(), "base.prisma,models.prisma".to_owned())]);
        // A model's field named datasource is no second schema.
        let found = propose(&[
            ("prisma/base.prisma", DATASOURCE),
            ("prisma/models.prisma", "model Job {\n  id Int @id\n  datasource String\n}\n"),
        ]);
        assert_eq!(read(&found), [("prisma-schema".to_owned(), "prisma".to_owned())]);
    }

    #[test]
    fn a_manifest_may_name_a_schema_above_its_folder() {
        let found = propose(&[
            ("packages/app/package.json", r#"{"prisma": {"schema": "../../database"}}"#),
            ("database/config/base.prisma", DATASOURCE),
            ("database/models/user.prisma", MODEL),
        ]);
        assert_eq!(read(&found), [("prisma-schema".to_owned(), "database".to_owned())]);
    }

    #[test]
    fn adopting_one_schema_leaves_the_others_proposed() {
        let files = [
            ("packages/prisma/schema.prisma", DATASOURCE),
            ("apps/example/prisma/schema.prisma", DATASOURCE),
        ];
        let root = tempfile::tempdir().unwrap();
        for (path, contents) in files {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, contents).unwrap();
        }
        let listed: Vec<String> = files.iter().map(|(path, _)| (*path).to_owned()).collect();
        let matched: Vec<(&str, &String)> = listed.iter().map(|file| ("**/*.prisma", file)).collect();
        let data = json!({"id": "data", "extractor": EXTRACTOR, "inputs": {"schemas": ["./packages/prisma/schema.prisma"]}});
        let found = candidates(&descriptor(), root.path(), &listed, &matched, &[&data]).unwrap();
        let adopted: Vec<&Value> = found.iter().map(|candidate| &candidate["adopted"]).collect();
        assert_eq!(adopted, [&Value::Null, &json!("data")]);
        assert_eq!(target(&json!({})), Value::Null);
        assert_eq!(target(&json!({"schema": "a/", "schemas": ["./b", "a"]})), json!(["a", "b"]));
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
        assert!(declares_datasource("\u{feff}datasource db {\n"));
    }
}
