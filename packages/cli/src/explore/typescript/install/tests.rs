use super::super::tests::{descriptor, repository};
use super::*;

fn proposals(root: &Path, files: &[String]) -> Vec<Value> {
    super::super::candidates(
        root,
        &descriptor(),
        files,
        files,
        &Committed::working_tree(root),
        &[],
        "**/tsconfig.json",
        1,
    )
}

#[test]
fn typescript_7_needs_the_typescript_6_api() {
    let (root, files) = repository(&[
        ("package.json", r#"{"name": "app", "types": "./index.ts"}"#),
        ("tsconfig.json", "{}"),
        ("index.ts", ""),
        ("pnpm-lock.yaml", ""),
    ]);
    std::fs::write(root.path().join("node_modules/typescript/package.json"), r#"{"version": "7.0.1"}"#).unwrap();
    let needs = &proposals(root.path(), &files)[0]["needs"];
    assert_eq!(needs[0]["kind"], "install");
    assert_eq!(
        needs[0]["message"],
        "the repository's TypeScript is TypeScript 7's native compiler, which has no compiler API: add the TypeScript 6 API beside it, pnpm add --save-dev --workspace-root @typescript/typescript6"
    );
    std::fs::create_dir_all(root.path().join("node_modules/@typescript/typescript6")).unwrap();
    std::fs::write(root.path().join("node_modules/@typescript/typescript6/package.json"), "{}").unwrap();
    assert_eq!(proposals(root.path(), &files)[0]["needs"], json!([]));
    // The TypeScript 6 API package alone is a compiler API too.
    std::fs::remove_dir_all(root.path().join("node_modules/typescript")).unwrap();
    assert_eq!(proposals(root.path(), &files)[0]["needs"], json!([]));
    // As the extractor reads them: an API package that is itself TypeScript 7 isn't one, and TypeScript 4 is too old.
    std::fs::write(
        root.path().join("node_modules/@typescript/typescript6/package.json"),
        r#"{"name": "@typescript/typescript6", "version": "7.0.0"}"#,
    )
    .unwrap();
    std::fs::create_dir_all(root.path().join("node_modules/@typescript/native-preview")).unwrap();
    std::fs::write(root.path().join("node_modules/@typescript/native-preview/package.json"), "{}").unwrap();
    let needs = &proposals(root.path(), &files)[0]["needs"];
    assert!(
        needs[0]["message"].as_str().unwrap().contains("TypeScript 7's native compiler"),
        "{needs}"
    );
    std::fs::create_dir_all(root.path().join("node_modules/typescript")).unwrap();
    std::fs::write(root.path().join("node_modules/typescript/package.json"), r#"{"version": "4.9.5"}"#).unwrap();
    assert_eq!(
        proposals(root.path(), &files)[0]["needs"][0]["message"],
        "the repository's TypeScript is 4.9.5, and the extractor reads TypeScript 5 or 6's compiler API: upgrade it"
    );
}

#[test]
fn a_prepare_step_that_installs_a_compiler_api_meets_the_need() {
    let (root, files) = repository(&[
        ("package.json", r#"{"name": "app", "types": "./index.ts"}"#),
        ("tsconfig.json", "{}"),
        ("index.ts", ""),
    ]);
    std::fs::write(root.path().join("node_modules/typescript/package.json"), r#"{"version": "7.0.1"}"#).unwrap();
    std::fs::create_dir_all(root.path().join(".github/projections")).unwrap();
    let environment = |run: &str, directory: &str| {
        std::fs::write(
            root.path().join(".github/projections/environment.json"),
            format!(
                r#"{{"format": "projections.environment", "version": 0, "prepare": [{{"id": "api", "run": {run}, "key": ["package-lock.json"], "directory": "{directory}"}}]}}"#
            ),
        )
        .unwrap();
    };
    for (run, directory, met) in [
        (r#"["npm", "install", "--no-save", "@typescript/typescript6"]"#, "", true),
        (r#"["pnpm", "add", "-D", "-w", "@typescript/typescript6@^6.0.2"]"#, "", true),
        (r#"["npm", "ci"]"#, "", false),
        (r#"["npm", "install", "--no-save", "typescript"]"#, "", false),
        (r#"["npm", "install", "--no-save", "@typescript/typescript6"]"#, "elsewhere", false),
        // Nothing installed, or installed outside the repository or into a package this can't name.
        (r#"["npm", "install", "--dry-run", "@typescript/typescript6"]"#, "", false),
        (r#"["npm", "install", "--package-lock-only", "@typescript/typescript6"]"#, "", false),
        (r#"["npm", "install", "--global", "@typescript/typescript6"]"#, "", false),
        (r#"["npm", "install", "--location=global", "@typescript/typescript6"]"#, "", false),
        (r#"["pnpm", "add", "--lockfile-only", "@typescript/typescript6"]"#, "", false),
        (r#"["pnpm", "--filter", "@acme/ui", "add", "@typescript/typescript6"]"#, "", false),
        (r#"["npm", "install", "-w", "packages/ui", "@typescript/typescript6"]"#, "", false),
        // A shell script, which explore doesn't read.
        (r#"["sh", "-c", "npm ci && npm install --no-save typescript@6"]"#, "", false),
    ] {
        environment(run, directory);
        let needs = &proposals(root.path(), &files)[0]["needs"];
        assert_eq!(needs.as_array().unwrap().is_empty(), met, "{run} in {directory:?}: {needs}");
    }
    // Only the steps the definition runs count: one that leaves the installing step out still needs the API.
    std::fs::write(
        root.path().join(".github/projections/environment.json"),
        r#"{"format": "projections.environment", "version": 0, "prepare": [
            {"id": "install", "run": ["npm", "ci"], "key": ["package-lock.json"]},
            {"id": "api", "run": ["npm", "install", "--no-save", "@typescript/typescript6"], "key": ["package-lock.json"]}]}"#,
    )
    .unwrap();
    let committed = Committed::working_tree(root.path());
    let runs = |prepare: Value| installed(root.path(), "", &committed, &json!({"execution": {"prepare": prepare}}));
    assert_eq!(runs(Value::Null), None);
    assert_eq!(runs(json!(["install", "api"])), None);
    assert_eq!(runs(json!(["install"])).unwrap()["kind"], "install");
    assert_eq!(runs(json!([])).unwrap()["kind"], "install");
}

#[test]
fn installing_the_typescript_6_api_beside_typescript_4_still_needs_an_upgrade() {
    let (root, files) = repository(&[
        ("package.json", r#"{"name": "app", "types": "./index.ts"}"#),
        ("tsconfig.json", "{}"),
        ("index.ts", ""),
    ]);
    std::fs::write(root.path().join("node_modules/typescript/package.json"), r#"{"version": "4.9.5"}"#).unwrap();
    std::fs::create_dir_all(root.path().join(".github/projections")).unwrap();
    let environment = |spec: &str| {
        std::fs::write(
            root.path().join(".github/projections/environment.json"),
            format!(
                r#"{{"format": "projections.environment", "version": 0, "prepare": [{{"id": "ts", "run": ["npm", "install", "--no-save", "{spec}"], "key": ["package-lock.json"]}}]}}"#
            ),
        )
        .unwrap();
    };
    // The extractor tries the API package only beside TypeScript 7 or none, so TypeScript 4 still needs upgrading.
    environment("@typescript/typescript6");
    let needs = &proposals(root.path(), &files)[0]["needs"];
    assert!(needs[0]["message"].as_str().unwrap().contains("upgrade it"), "{needs}");
    environment("typescript@6");
    assert_eq!(proposals(root.path(), &files)[0]["needs"], json!([]));
}

#[test]
fn an_install_only_the_working_tree_has_is_still_needed_by_every_revision() {
    // The working tree added the TypeScript 6 API beside TypeScript 7, and installed both; the last commit
    // declares TypeScript 7 alone, through the workspace's catalog, so every revision installs no compiler API.
    let (root, files) = repository(&[
        (
            "package.json",
            r#"{"name": "app", "types": "./index.ts", "devDependencies": {"typescript": "catalog:", "@typescript/typescript6": "^6.0.2"}}"#,
        ),
        ("pnpm-workspace.yaml", "catalog:\n  typescript: ^7.0.1\n"),
        ("tsconfig.json", "{}"),
        ("index.ts", ""),
        ("pnpm-lock.yaml", ""),
    ]);
    std::fs::write(root.path().join("node_modules/typescript/package.json"), r#"{"version": "7.0.1"}"#).unwrap();
    std::fs::create_dir_all(root.path().join("node_modules/@typescript/typescript6")).unwrap();
    std::fs::write(
        root.path().join("node_modules/@typescript/typescript6/package.json"),
        r#"{"version": "6.0.2"}"#,
    )
    .unwrap();
    let commit = tempfile::tempdir().unwrap();
    std::fs::write(
        commit.path().join("package.json"),
        r#"{"name": "app", "types": "./index.ts", "devDependencies": {"typescript": "catalog:"}}"#,
    )
    .unwrap();
    std::fs::write(commit.path().join("pnpm-workspace.yaml"), "catalog:\n  typescript: ^7.0.1\n").unwrap();
    let propose = |committed: &Path| {
        super::super::candidates(
            root.path(),
            &descriptor(),
            &files,
            &files,
            &Committed::working_tree(committed),
            &[],
            "**/tsconfig.json",
            1,
        )
    };
    let native = "the repository's TypeScript is TypeScript 7's native compiler, which has no compiler API: add the TypeScript 6 API beside it, pnpm add --save-dev --workspace-root @typescript/typescript6";
    assert_eq!(
        propose(commit.path())[0]["needs"],
        json!([{"kind": "install", "message": format!("this working tree has the install, but the last commit doesn't ({native}): {EVERY_REVISION}")}])
    );
    // Without it in the working tree either, the need says every revision needs it too.
    std::fs::remove_dir_all(root.path().join("node_modules/@typescript")).unwrap();
    assert_eq!(
        propose(commit.path())[0]["needs"],
        json!([{"kind": "install", "message": format!("{native} ({EVERY_REVISION})")}])
    );
    // Once committed, every revision from then on installs it: the working tree's install is all that's left.
    assert_eq!(propose(root.path())[0]["needs"], json!([{"kind": "install", "message": native}]));
    // A commit declaring TypeScript 5, or no TypeScript at all, adds nothing to what the working tree needs.
    std::fs::write(
        commit.path().join("package.json"),
        r#"{"devDependencies": {"typescript": "~5.9.3"}}"#,
    )
    .unwrap();
    assert_eq!(propose(commit.path())[0]["needs"], json!([{"kind": "install", "message": native}]));
    std::fs::write(commit.path().join("package.json"), "{}").unwrap();
    assert_eq!(propose(commit.path())[0]["needs"], json!([{"kind": "install", "message": native}]));
}

#[test]
fn an_api_package_that_is_the_native_compiler_at_the_last_commit_is_still_needed() {
    // The last commit declares only the API package, aliased to the native compiler; the working tree has the
    // real API installed in its place.
    let (root, files) = repository(&[
        (
            "package.json",
            r#"{"name": "app", "types": "./index.ts", "devDependencies": {"@typescript/typescript6": "^6.0.2"}}"#,
        ),
        ("tsconfig.json", "{}"),
        ("index.ts", ""),
    ]);
    std::fs::remove_dir_all(root.path().join("node_modules/typescript")).unwrap();
    std::fs::create_dir_all(root.path().join("node_modules/@typescript/typescript6")).unwrap();
    std::fs::write(
        root.path().join("node_modules/@typescript/typescript6/package.json"),
        r#"{"version": "6.0.2"}"#,
    )
    .unwrap();
    assert_eq!(proposals(root.path(), &files)[0]["needs"], json!([]));
    let commit = tempfile::tempdir().unwrap();
    std::fs::write(
        commit.path().join("package.json"),
        r#"{"devDependencies": {"@typescript/typescript6": "npm:@typescript/native-preview@^7"}}"#,
    )
    .unwrap();
    let found = super::super::candidates(
        root.path(),
        &descriptor(),
        &files,
        &files,
        &Committed::working_tree(commit.path()),
        &[],
        "**/tsconfig.json",
        1,
    );
    let message = found[0]["needs"][0]["message"].as_str().unwrap();
    assert!(
        message.starts_with(
            "this working tree has the install, but the last commit doesn't (the repository's TypeScript is TypeScript 7's native compiler"
        ),
        "{message}"
    );
}
