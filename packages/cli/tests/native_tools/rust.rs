//! Cargo workspace dependencies and the Rust public API.

use std::{fs, process::Command};

use projections_cli::engine;
use serde_json::json;

use crate::common::{Scratch, api_compatibility, collect, copy, definition, ecosystem, fixtures, items, selected, tool, verdicts};

#[test]
fn native_cargo_resolves_actual_workspace_dependencies() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS"]) {
        return;
    }
    let scratch = Scratch::new();
    let root = &scratch.0;
    copy(&fixtures("cargo-dependencies").join("cargo"), root, &["target", "generated-"]);
    let state = collect(
        root,
        &ecosystem("cargo-dependencies", json!({"cargoPath":tool("PROJECTIONS_CARGO","cargo")})),
        true,
    )
    .unwrap();
    assert_eq!(items(&state, "entities").len(), 2);
    assert_eq!(items(&state, "relationships").len(), 1);
    assert!(!state.to_string().contains(root.to_str().unwrap()));
}

/// One commit extracted in place and in a worktree gives one extraction: a
/// lockfile Git ignores (a developer's, or one an earlier extraction left in a
/// reused workspace) never decides the versions, and a doc-only change shows no
/// dependency changes. The registry is a vendored directory, so Cargo resolves
/// offline: the ignored lockfile pins `dep` 1.0.0 and the revision's resolution is 1.1.0.
#[test]
fn native_cargo_extracts_a_commit_alike_in_place_and_in_a_worktree() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS"]) {
        return;
    }
    let scratch = Scratch::new();
    let root = &scratch.0;
    let write = |path: &str, text: &str| {
        let path = root.join(path);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, text).unwrap();
    };
    write(
        "Cargo.toml",
        "[workspace]\n\n[package]\nname = \"app\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[dependencies]\ndep = \"1\"\n",
    );
    write("src/lib.rs", "");
    write(
        ".cargo/config.toml",
        "[source.crates-io]\nreplace-with = \"vendored\"\n\n[source.vendored]\ndirectory = \"vendor\"\n",
    );
    for version in ["1.0.0", "1.1.0"] {
        write(
            &format!("vendor/dep-{version}/Cargo.toml"),
            &format!("[package]\nname = \"dep\"\nversion = \"{version}\"\nedition = \"2021\"\n"),
        );
        write(&format!("vendor/dep-{version}/src/lib.rs"), "");
        write(&format!("vendor/dep-{version}/.cargo-checksum.json"), r#"{"files":{}}"#);
    }
    write(".gitignore", "/Cargo.lock\n/target/\n");
    let mut deps = ecosystem("cargo-dependencies", json!({"cargoPath": tool("PROJECTIONS_CARGO", "cargo")}));
    deps["id"] = json!("deps");
    write(".projections/deps.json", &deps.to_string());
    let git = |args: &[&str]| {
        let output = Command::new("git")
            .args([
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "commit.gpgsign=false",
                "-c",
                "user.name=Fixture",
            ])
            .args(["-c", "user.email=fixture@example.invalid"])
            .args(args)
            .current_dir(root)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "--quiet", "--template="]);
    git(&["add", "--all"]);
    git(&["commit", "--quiet", "-m", "dependencies"]);
    let first = git(&["rev-parse", "HEAD"]);
    write("README.md", "Documentation only.\n");
    git(&["add", "--all"]);
    git(&["commit", "--quiet", "-m", "docs"]);
    let stale = "version = 4\n\n[[package]]\nname = \"app\"\nversion = \"0.1.0\"\ndependencies = [\n \"dep\",\n]\n\n[[package]]\nname = \"dep\"\nversion = \"1.0.0\"\nsource = \"registry+https://github.com/rust-lang/crates.io-index\"\n";
    write("Cargo.lock", stale);
    let cache = Scratch::new();
    let show = |revision: &str| {
        let output = Command::new(env!("CARGO_BIN_EXE_projections"))
            .args([
                "show",
                revision,
                "-p",
                "deps",
                "--trust",
                "--workspace",
                "worktree",
                "--no-cache",
                "--json",
            ])
            .current_dir(root)
            .env("PROJECTIONS_CACHE_DIR", &cache.0)
            .env("GIT_CONFIG_GLOBAL", "/dev/null")
            .output()
            .unwrap();
        assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
        serde_json::from_slice::<serde_json::Value>(&output.stdout).unwrap()
    };
    let in_place = show("HEAD");
    let materialized = show(&first);
    assert_eq!(in_place["provenance"]["execution"]["source"], "local-in-place");
    assert_eq!(materialized["provenance"]["execution"]["source"], "local-workspace");
    let graph = |document: &serde_json::Value| {
        (
            document["extraction"]["entities"].clone(),
            document["extraction"]["relationships"].clone(),
        )
    };
    assert_eq!(graph(&in_place), graph(&materialized));
    let dep = items(&in_place["extraction"], "entities")
        .iter()
        .find(|entity| entity["label"] == "dep")
        .unwrap();
    assert_eq!(dep["data"]["version"], "1.1.0", "{dep}");
    assert!(dep["id"].as_str().unwrap().ends_with("@1"), "{dep}");
    // A worktree reused for the same commit agrees too, and the developer's lockfile is untouched.
    assert_eq!(graph(&show(&first)), graph(&in_place));
    assert_eq!(fs::read_to_string(root.join("Cargo.lock")).unwrap(), stale);
}

/// rust-public-api on a facade crate whose API is a workspace crate's, re-exported
/// with `pub use inner::*` and one explicit `pub use`: the builder crate's items
/// are the facade's, at the paths users import them by. Requires a nightly
/// toolchain (`PROJECTIONS_RUST_NIGHTLY`, default `nightly`).
#[test]
fn native_rust_public_api_expands_glob_re_exports_of_workspace_crates() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS", "PROJECTIONS_NATIVE_RUST"]) {
        return;
    }
    let scratch = Scratch::new();
    let root = &scratch.0;
    copy(&fixtures("rust-public-api").join("glob-reexport"), root, &["target", "Cargo.lock"]);
    let d = definition(
        "rust-public-api",
        json!({"toolchain": tool("PROJECTIONS_RUST_NIGHTLY", "nightly"), "package": "facade"}),
        json!({"timeoutMs":300000,"environment":["HOME","RUSTUP_HOME","CARGO_HOME"],"network":false}),
    );
    let extraction = collect(root, &d, true).unwrap();
    let entities = items(&extraction, "entities");
    let declared: Vec<(&str, &str)> = entities
        .iter()
        .filter(|entity| entity["kind"] != "impl")
        .map(|entity| (entity["id"].as_str().unwrap(), entity["kind"].as_str().unwrap()))
        .collect();
    assert_eq!(
        declared,
        [
            ("rust:facade", "crate"),
            ("rust:facade::Arg", "re-export"),
            // Behind a feature only the facade's dependency on the builder enables.
            ("rust:facade::ColorChoice", "enum"),
            ("rust:facade::ColorChoice::Auto", "variant"),
            ("rust:facade::ColorChoice::Never", "variant"),
            // Both glob- and explicitly re-exported.
            ("rust:facade::Command", "struct"),
            ("rust:facade::Command::name", "method"),
            ("rust:facade::Command::new", "method"),
            ("rust:facade::FromArgs", "trait"),
            ("rust:facade::FromArgs::from_args", "method"),
            ("rust:facade::builder", "module"),
            ("rust:facade::builder::Arg", "struct"),
            ("rust:facade::builder::ArgGroup", "struct"),
            ("rust:facade::parse", "function"),
        ]
    );
    let entity = |id: &str| entities.iter().find(|entity| entity["id"] == id).unwrap();
    // The facade's own `parse` hides the builder's.
    assert_eq!(entity("rust:facade::parse")["data"]["signature"], "pub fn parse() -> Command");
    assert_eq!(
        entity("rust:facade::builder::ArgGroup")["evidence"][0]["source"],
        "inner/src/builder.rs"
    );
    assert!(entities.iter().any(|entity| entity["id"] == "rust:facade::Command: Send"));
    assert!(extraction["metadata"].get("limitations").is_none());
}

/// rust-public-api on a workspace member through its own manifest: Cargo runs
/// rustdoc in the workspace root, so evidence names files from there, not from
/// the member's directory twice. Requires a nightly toolchain
/// (`PROJECTIONS_RUST_NIGHTLY`, default `nightly`).
#[test]
fn native_rust_public_api_names_a_workspace_members_files_from_the_workspace_root() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS", "PROJECTIONS_NATIVE_RUST"]) {
        return;
    }
    let scratch = Scratch::new();
    let root = &scratch.0;
    copy(&fixtures("rust-public-api").join("glob-reexport"), root, &["target", "Cargo.lock"]);
    let d = definition(
        "rust-public-api",
        json!({"toolchain": tool("PROJECTIONS_RUST_NIGHTLY", "nightly"), "manifestPath": "facade/Cargo.toml"}),
        json!({"timeoutMs":300000,"environment":["HOME","RUSTUP_HOME","CARGO_HOME"],"network":false}),
    );
    let extraction = collect(root, &d, true).unwrap();
    let entities = items(&extraction, "entities");
    let source = |id: &str| entities.iter().find(|entity| entity["id"] == id).unwrap()["evidence"][0]["source"].clone();
    assert_eq!(source("rust:facade"), "facade/src/lib.rs");
    assert_eq!(source("rust:facade::parse"), "facade/src/lib.rs");
    // A glob-re-exported item, from the other member.
    assert_eq!(source("rust:facade::builder::ArgGroup"), "inner/src/builder.rs");
    for entity in entities {
        let source = entity["evidence"][0]["source"].as_str().unwrap_or_default();
        assert!(!source.starts_with("facade/facade/"), "{entity}");
    }
}

/// rust-public-api on two real revisions of a crate, classified by the
/// api-compatibility comparator. Requires a nightly toolchain
/// (`PROJECTIONS_RUST_NIGHTLY`, default `nightly`). When cargo-semver-checks is
/// installed, every item it reports is also classified as breaking.
#[test]
fn native_rust_public_api_classifies_cargo_semver_changes() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS", "PROJECTIONS_NATIVE_RUST"]) {
        return;
    }
    let toolchain = tool("PROJECTIONS_RUST_NIGHTLY", "nightly");
    let scratch = Scratch::new();
    let root = &scratch.0.join("repository");
    let fixture = fixtures("rust-public-api").join("compatibility");
    let collect_side = |side: &str| {
        let _ = fs::remove_dir_all(root.join("src"));
        copy(&fixture.join(side), root, &["target"]);
        let d = definition(
            "rust-public-api",
            json!({"toolchain": toolchain}),
            json!({"timeoutMs":300000,"environment":["HOME","RUSTUP_HOME","CARGO_HOME"],"network":false}),
        );
        let extraction = collect(root, &d, true).unwrap();
        engine("normalize", json!({"extraction":extraction})).unwrap()
    };
    let before = collect_side("before");
    let after = collect_side("after");
    assert_eq!(after["metadata"]["ecosystem"], "rust");
    let stats = items(&after, "entities")
        .iter()
        .find(|entity| entity["id"] == "rust:throttle::Stats")
        .unwrap();
    assert_eq!(stats["data"]["contract"]["nonExhaustive"], true);
    assert!(
        items(&before, "entities")
            .iter()
            .any(|entity| entity["id"] == "rust:throttle::Limiter: Send")
    );

    let comparison = api_compatibility(&before, &after);
    assert_eq!(comparison["metadata"]["compatibility"]["ecosystem"], "rust");
    let verdicts = verdicts(&comparison, &before, &after);
    for (label, level, rule) in [
        ("tick", "breaking", "trait-new-item-no-default"),
        ("elapsed", "additive", "trait-new-default-item"),
        ("window", "breaking", "struct-add-public-field-when-no-private"),
        ("Throttle", "breaking", "enum-variant-new"),
        ("impl Send", "breaking", "item-remove"),
        ("capacity", "breaking", "const-fn-removed"),
        ("check", "breaking", "fn-change-arity"),
        ("reset", "breaking", "item-remove"),
        ("remaining", "additive", "item-new"),
        ("Stats", "additive", "item-new"),
        ("DEFAULT_BURST", "unknown", "constant-value"),
    ] {
        assert!(
            verdicts
                .iter()
                .any(|(found, found_level, rules)| found == label && found_level == level && rules.contains(&rule.to_owned())),
            "{label} is not {level} by {rule}: {verdicts:#?}"
        );
    }

    // cargo-semver-checks, the de facto tool, is never installed by Projections;
    // when the developer has it, its findings must all be breaking here too.
    let semver_checks = Command::new(tool("PROJECTIONS_CARGO", "cargo"))
        .args(["semver-checks", "--version"])
        .output();
    if !semver_checks.is_ok_and(|output| output.status.success()) {
        eprintln!("cargo-semver-checks is not installed; skipping its cross-check");
        return;
    }
    let baseline = scratch.0.join("baseline");
    copy(&fixture.join("before"), &baseline, &["target"]);
    // The fixture bumps the major version, so check it as a minor release to report every break.
    let output = Command::new(tool("PROJECTIONS_CARGO", "cargo"))
        .current_dir(root)
        .env("RUSTUP_TOOLCHAIN", &toolchain)
        .args(["semver-checks", "check-release", "--release-type", "minor", "--baseline-root"])
        .arg(&baseline)
        .output()
        .unwrap();
    let report = String::from_utf8_lossy(&output.stdout).into_owned() + &String::from_utf8_lossy(&output.stderr);
    let lints: Vec<&str> = report
        .lines()
        .filter_map(|line| line.trim().strip_prefix("--- failure "))
        .filter_map(|line| line.split(':').next())
        .collect();
    assert!(!lints.is_empty(), "cargo-semver-checks reported nothing:\n{report}");
    let labels = |lint: &str| -> &[&str] {
        match lint {
            "auto_trait_impl_removed" => &["impl Send", "impl Sync"],
            "constructible_struct_adds_field" => &["window"],
            "enum_variant_added" => &["Throttle"],
            "inherent_method_const_removed" => &["capacity"],
            "inherent_method_missing" => &["reset"],
            "method_parameter_count_changed" => &["check"],
            "trait_method_added" => &["tick"],
            other => panic!("cargo-semver-checks reports {other}, which this test doesn't map:\n{report}"),
        }
    };
    for lint in lints {
        for label in labels(lint) {
            assert!(
                verdicts.iter().any(|(found, level, _)| found == label && level == "breaking"),
                "cargo-semver-checks reports {lint} for {label}, which isn't breaking here"
            );
        }
    }
}
