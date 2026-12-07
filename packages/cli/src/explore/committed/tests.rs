use super::*;

/// A project with `files` (path and text) as its last commit has them.
fn project(files: &[(&str, &str)]) -> tempfile::TempDir {
    let project = tempfile::tempdir().unwrap();
    for (path, text) in files {
        let path = project.path().join(path);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, text).unwrap();
    }
    project
}

#[test]
fn a_declared_range_is_the_nearest_manifest_that_names_the_package_with_its_catalog_resolved() {
    let project = project(&[
        (
            "package.json",
            r#"{"devDependencies": {"typescript": "catalog:", "@typescript/typescript6": "catalog:legacy"}}"#,
        ),
        ("packages/app/package.json", r#"{"dependencies": {"@nestjs/core": "^10.4.1"}}"#),
        (
            "pnpm-workspace.yaml",
            "packages:\n  - packages/*\ncatalog:\n  'typescript': ^7.0.0-dev.1 # native\n  vite: ^6\ncatalogs:\n  legacy:\n    \"@typescript/typescript6\": ~6.0.2\n",
        ),
        // A workspace of its own, nested, whose catalog is written as a flow mapping.
        ("apps/api/package.json", r#"{"devDependencies": {"typescript": "catalog:"}}"#),
        ("apps/api/pnpm-workspace.yaml", "catalog: {typescript: '^5.9.3'}\n"),
    ]);
    let committed = Committed::working_tree(project.path());
    let typescript = committed.declared("packages/app", "typescript").unwrap();
    assert_eq!(
        (typescript.manifest.as_str(), typescript.range.as_str()),
        ("package.json", "^7.0.0-dev.1")
    );
    assert_eq!(
        committed.declared("packages/app", "@typescript/typescript6").unwrap().range,
        "~6.0.2"
    );
    assert_eq!(
        committed.declared("packages/app", "@nestjs/core").unwrap().manifest,
        "packages/app/package.json"
    );
    assert!(committed.declared("packages/app", "react").is_none());
    assert_eq!(committed.declared("apps/api/src", "typescript").unwrap().range, "^5.9.3");

    let declared = |range: &str| Declared {
        manifest: "package.json".to_owned(),
        range: range.to_owned(),
    };
    assert_eq!(
        declared("npm:@typescript/native-preview@^7.0.0").alias(),
        Some("@typescript/native-preview")
    );
    assert_eq!(declared("npm:@typescript/native-preview@^7.0.0").version_range(), "^7.0.0");
    assert_eq!(declared("npm:typescript@5.9.3").alias(), Some("typescript"));
    assert_eq!(declared("^5.9.3").alias(), None);
}

#[test]
fn an_install_is_what_the_governing_lockfile_locks_else_the_declared_range() {
    let project = project(&[
        (
            "package.json",
            r#"{"devDependencies": {"typescript": ">=5.4 <8", "@typescript/typescript6": "^6.0.2"}}"#,
        ),
        ("packages/server/package.json", r#"{"dependencies": {"@nestjs/core": "^9.0.0"}}"#),
        (
            "pnpm-lock.yaml",
            concat!(
                "lockfileVersion: '9.0'\n",
                "importers:\n",
                "  .:\n",
                "    devDependencies:\n",
                "      typescript:\n",
                "        specifier: '>=5.4 <8'\n",
                "        version: 7.0.1\n",
                "  packages/server:\n",
                "    dependencies:\n",
                "      '@nestjs/core':\n",
                "        specifier: ^9.0.0\n",
                "        version: 9.4.3\n",
                "      typescript:\n",
                "        specifier: ^5.9.3\n",
                "        version: 5.9.3\n",
            ),
        ),
        // Yarn's and Bun's lockfiles say nothing here; Bun's wins over pnpm's beside it, as the runner chooses.
        (
            "packages/legacy/package.json",
            r#"{"dependencies": {"@nestjs/core": "npm:@nestjs/core@8.4.7"}}"#,
        ),
        ("packages/legacy/yarn.lock", ""),
        ("packages/bun/package.json", r#"{"dependencies": {"@nestjs/core": "^9.0.0"}}"#),
        ("packages/bun/bun.lock", "{}"),
        ("packages/bun/pnpm-lock.yaml", "lockfileVersion: '9.0'\n"),
    ]);
    let committed = Committed::working_tree(project.path());
    let (typescript, nest) = ([5, 0, 0], [7, 0, 0]);
    let fit = |directory: &str, package: &str, low, high| committed.install(directory, package).unwrap().fit(low, high);
    // The root's range can't tell; its lockfile locks TypeScript 7 at the root, 5.9.3 where the server resolves it.
    assert_eq!(fit("", "typescript", typescript, nest), Some(Fit::Above));
    assert_eq!(fit("packages/server/src", "typescript", typescript, nest), Some(Fit::Within));
    // Declared, but not in the lockfile: committed without its lockfile, no revision installs it.
    let api = committed.install("", "@typescript/typescript6").unwrap();
    assert!(!api.installed());
    assert_eq!(api.source, "pnpm-lock.yaml");
    let minimum = ([9, 3, 0], [u64::MAX; 3]);
    assert_eq!(fit("packages/server", "@nestjs/core", minimum.0, minimum.1), Some(Fit::Within));
    // Without a lockfile read here, the declared range, an alias's own included.
    let legacy = committed.install("packages/legacy", "@nestjs/core").unwrap();
    assert_eq!(
        (legacy.package.as_str(), legacy.source.as_str(), legacy.fit(minimum.0, minimum.1)),
        ("@nestjs/core", "packages/legacy/package.json", Some(Fit::Below))
    );
    assert_eq!(fit("packages/bun", "@nestjs/core", minimum.0, minimum.1), None);
}

#[test]
fn each_file_is_read_once() {
    let reads = std::cell::Cell::new(0);
    let committed = Committed::new(
        Box::new(|path| {
            reads.set(reads.get() + 1);
            (path == "package.json").then(|| r#"{"devDependencies": {"typescript": "^5.9.3"}}"#.to_owned())
        }),
        "",
    );
    for _ in 0..3 {
        assert!(committed.declared("packages/a/src", "typescript").is_some());
    }
    // packages/a/src, packages/a, packages and the root's package.json, each once.
    assert_eq!(reads.get(), 4);
}

#[test]
fn a_nested_project_reads_the_lockfile_at_the_repository_root() {
    // A project at packages/app, whose packages the repository's root lockfile locks.
    let repository = project(&[
        (
            "package-lock.json",
            r#"{"lockfileVersion": 3, "packages": {
            "node_modules/typescript": {"version": "5.9.3"},
            "packages/app/node_modules/typescript": {"version": "7.0.1"}
        }}"#,
        ),
        ("packages/app/package.json", r#"{"devDependencies": {"typescript": ">=5.4 <8"}}"#),
    ]);
    let root = repository.path().to_owned();
    let committed = Committed::new(Box::new(move |path| std::fs::read_to_string(root.join(path)).ok()), "packages/app");
    let install = committed.install("", "typescript").unwrap();
    assert_eq!(
        (install.source.as_str(), install.fit([5, 0, 0], [7, 0, 0])),
        ("package-lock.json", Some(Fit::Above))
    );
    assert_eq!(committed.declared("", "typescript").unwrap().manifest, "package.json");
    // The extractor resolves packages no higher than the project: what the lockfile locks for the repository's root
    // isn't the project's.
    let api = committed.install("", "@typescript/typescript6");
    assert!(api.is_some_and(|install| !install.installed()));
}
