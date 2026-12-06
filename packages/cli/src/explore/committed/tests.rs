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
        directory: String::new(),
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
fn an_install_is_judged_by_its_range_and_when_that_cannot_tell_by_the_lockfile() {
    let project = project(&[
        (
            "package.json",
            r#"{"devDependencies": {"typescript": ">=5.4 <8", "@typescript/typescript6": "npm:@typescript/native-preview@^7"}}"#,
        ),
        ("packages/server/package.json", r#"{"dependencies": {"@nestjs/core": "^9.0.0"}}"#),
        (
            "packages/legacy/package.json",
            r#"{"dependencies": {"@nestjs/core": "npm:@nestjs/core@8.4.7"}}"#,
        ),
        ("packages/legacy/yarn.lock", ""),
        (
            "pnpm-lock.yaml",
            concat!(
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
            ),
        ),
    ]);
    let committed = Committed::working_tree(project.path());
    let typescript = committed.install("packages/server", "typescript", [5, 0, 0], [7, 0, 0]).unwrap();
    assert_eq!((typescript.package.as_str(), typescript.fit), ("typescript", Some(Fit::Above)));
    // An alias installs another package, with the alias's range.
    let api = committed.install("", "@typescript/typescript6", [5, 0, 0], [7, 0, 0]).unwrap();
    assert_eq!((api.package.as_str(), api.fit), ("@typescript/native-preview", Some(Fit::Above)));
    let nest = |directory: &str| committed.install(directory, "@nestjs/core", [9, 3, 0], [u64::MAX; 3]).unwrap();
    assert_eq!(nest("packages/server").fit, Some(Fit::Within));
    assert_eq!(
        (nest("packages/legacy").package.as_str(), nest("packages/legacy").fit),
        ("@nestjs/core", Some(Fit::Below))
    );
    // Neither the range nor a lockfile read here tells.
    std::fs::write(
        project.path().join("packages/legacy/package.json"),
        r#"{"dependencies": {"@nestjs/core": "^9.0.0"}}"#,
    )
    .unwrap();
    let committed = Committed::working_tree(project.path());
    assert_eq!(
        committed
            .install("packages/legacy", "@nestjs/core", [9, 3, 0], [u64::MAX; 3])
            .unwrap()
            .fit,
        None
    );
}

#[test]
fn each_file_is_read_once() {
    let reads = std::cell::Cell::new(0);
    let committed = Committed::new(Box::new(|path| {
        reads.set(reads.get() + 1);
        (path == "package.json").then(|| r#"{"devDependencies": {"typescript": "^5.9.3"}}"#.to_owned())
    }));
    for _ in 0..3 {
        assert!(committed.declared("packages/a/src", "typescript").is_some());
    }
    // packages/a/src, packages/a, packages and the root's package.json, each once.
    assert_eq!(reads.get(), 4);
}
