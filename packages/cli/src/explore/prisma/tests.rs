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
fn a_prisma_8_schema_is_proposed_and_needs_the_contract_it_is_read_from_committed() {
    const SCHEMA: &str = "// use prisma-8\ncapabilities { +postgres18 }\n";
    let found = propose(&[("contract.prisma", SCHEMA)]);
    assert_eq!(read(&found), [("prisma-schema".to_owned(), "contract.prisma".to_owned())]);
    let needs = found[0]["needs"].as_array().unwrap();
    assert_eq!(needs.len(), 1, "{needs:?}");
    assert!(needs[0]["message"].as_str().unwrap().contains("prisma contract emit"), "{needs:?}");
    // Beside it, as Prisma writes it, or the revision's only one elsewhere: nothing more to do.
    for contract in ["contract.json", "generated/contract.json"] {
        let found = propose(&[("contract.prisma", SCHEMA), (contract, "{}")]);
        assert!(found[0].get("needs").is_none(), "{contract}: {found:?}");
    }
    // Schemas read as one, each beside its own contract: one must be named, as the extractor requires.
    let found = propose(&[
        ("a/one.prisma", SCHEMA),
        ("a/one.json", "{}"),
        ("a/two.prisma", SCHEMA),
        ("a/two.json", "{}"),
    ]);
    let needs = found
        .iter()
        .flat_map(|item| item["needs"].as_array().cloned().unwrap_or_default())
        .collect::<Vec<_>>();
    assert!(
        needs
            .iter()
            .any(|need| need["message"].as_str().unwrap().contains("each have their own contract")),
        "{found:?}"
    );
    // Only the last extension gives way to `.json`, beside other projects' contracts.
    let found = propose(&[
        ("db/report.prisma.prisma", SCHEMA),
        ("db/report.prisma.json", "{}"),
        ("a/contract.json", "{}"),
        ("b/contract.json", "{}"),
    ]);
    assert!(found[0].get("needs").is_none(), "{found:?}");
}

#[test]
fn the_template_s_proposal_needs_the_project_s_own_prisma_too() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("schema.prisma"), MODEL).unwrap();
    let file = "schema.prisma".to_owned();
    let needs = template_needs(root.path(), &[("**/*.prisma", &file)]).unwrap();
    assert!(needs[0]["message"].as_str().unwrap().contains("isn't installed"), "{needs:?}");
    std::fs::create_dir_all(root.path().join("node_modules/prisma")).unwrap();
    std::fs::write(root.path().join("node_modules/prisma/package.json"), r#"{"version":"6.19.3"}"#).unwrap();
    assert!(template_needs(root.path(), &[("**/*.prisma", &file)]).is_none());
}

#[test]
fn a_nested_project_s_schema_finds_prisma_hoisted_to_the_repository_root() {
    let root = tempfile::tempdir().unwrap();
    let project = root.path().join("apps/api");
    std::fs::create_dir_all(project.join("prisma")).unwrap();
    assert!(uninstalled_prisma(root.path(), &project, "prisma").is_some());
    std::fs::create_dir_all(root.path().join("node_modules/prisma")).unwrap();
    std::fs::write(root.path().join("node_modules/prisma/package.json"), r#"{"version":"6.19.3"}"#).unwrap();
    assert!(uninstalled_prisma(root.path(), &project, "prisma").is_none());
    // Never above the repository: the same project, bounded at itself, finds none.
    assert!(uninstalled_prisma(&project, &project, "prisma").is_some());
}

#[test]
fn a_prisma_5_to_7_schema_needs_the_project_s_own_prisma_installed() {
    let found = propose(&[("prisma/schema.prisma", DATASOURCE)]);
    let needs = found[0]["needs"].as_array().unwrap();
    assert!(
        needs[0]["message"].as_str().unwrap().contains("Prisma isn't installed"),
        "{needs:?}"
    );
    let installed = |version: &str| {
        propose(&[
            ("prisma/schema.prisma", DATASOURCE),
            (
                "node_modules/prisma/package.json",
                &format!(r#"{{"name":"prisma","version":"{version}"}}"#),
            ),
        ])
    };
    assert!(installed("6.19.3")[0].get("needs").is_none());
    let old = installed("4.16.2");
    assert!(
        old[0]["needs"][0]["message"].as_str().unwrap().contains("Prisma is 4.16.2"),
        "{old:?}"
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
fn named_folders_do_not_read_undetected_prisma_8_files() {
    let root = tempfile::tempdir().unwrap();
    std::fs::create_dir(root.path().join("db")).unwrap();
    std::fs::write(root.path().join("package.json"), r#"{"prisma":{"schema":"db"}}"#).unwrap();
    std::fs::write(root.path().join("db/schema.prisma"), DATASOURCE).unwrap();
    std::fs::write(root.path().join("db/contract.prisma"), "// use prisma-8\n").unwrap();
    let listed = ["package.json".to_owned(), "db/schema.prisma".to_owned()];
    let matched = vec![("**/*.prisma", &listed[1])];
    let found = candidates(&descriptor(), root.path(), &listed, &matched, &[]).unwrap();
    assert_eq!(read(&found), [("prisma-schema".to_owned(), "db/schema.prisma".to_owned())]);
}

#[cfg(unix)]
#[test]
fn prisma_discovery_does_not_read_or_propose_symlinks_or_oversized_files() {
    use std::os::unix::fs::symlink;
    let root = tempfile::tempdir().unwrap();
    let outside = tempfile::tempdir().unwrap();
    std::fs::write(outside.path().join("contract.prisma"), "// use prisma-8\n").unwrap();
    std::fs::create_dir(root.path().join("db")).unwrap();
    std::fs::write(root.path().join("db/schema.prisma"), DATASOURCE).unwrap();
    symlink(outside.path().join("contract.prisma"), root.path().join("db/link.prisma")).unwrap();
    let large = std::fs::File::create(root.path().join("db/large.prisma")).unwrap();
    large.set_len(super::super::constants::MAX_PRISMA_DISCOVERY_FILE_BYTES + 1).unwrap();
    std::fs::write(root.path().join("package.json"), r#"{"prisma":{"schema":"db"}}"#).unwrap();
    let listed = [
        "package.json".to_owned(),
        "db/schema.prisma".to_owned(),
        "db/link.prisma".to_owned(),
        "db/large.prisma".to_owned(),
    ];
    let matched: Vec<_> = listed
        .iter()
        .filter(|file| file.ends_with(".prisma"))
        .map(|file| ("**/*.prisma", file))
        .collect();
    let found = candidates(&descriptor(), root.path(), &listed, &matched, &[]).unwrap();
    assert_eq!(read(&found), [("prisma-schema".to_owned(), "db/schema.prisma".to_owned())]);
    assert_eq!(found[0]["basis"]["examples"], json!(["db/schema.prisma"]));

    std::fs::write(root.path().join("db/schema.prisma"), MODEL).unwrap();
    let listed = ["db/schema.prisma".to_owned(), "db/link.prisma".to_owned()];
    let matched: Vec<_> = listed.iter().map(|file| ("**/*.prisma", file)).collect();
    let found = candidates(&descriptor(), root.path(), &listed, &matched, &[]).unwrap();
    assert_eq!(read(&found), [("prisma-schema".to_owned(), "db/schema.prisma".to_owned())]);

    let matched = vec![("**/*.prisma", &listed[1])];
    assert!(candidates(&descriptor(), root.path(), &listed, &matched, &[]).unwrap().is_empty());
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
