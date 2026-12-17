//! Cargo workspace dependencies and the Rust public API.

use std::{fs, path::Path, process::Command};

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

/// rust-public-api on a facade whose `serve` module's items move into a sibling
/// workspace crate, from private modules there, that it re-exports by name:
/// they're documented at the facade's paths as before, so the move compares as
/// one `reexportedFrom` change per moved item, and a later signature change in
/// the sibling shows in the facade's API. Requires a nightly toolchain
/// (`PROJECTIONS_RUST_NIGHTLY`, default `nightly`).
#[test]
fn native_rust_public_api_expands_named_re_exports_of_workspace_crates() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS", "PROJECTIONS_NATIVE_RUST"]) {
        return;
    }
    let scratch = Scratch::new();
    let root = &scratch.0.join("repository");
    let fixture = fixtures("rust-public-api").join("named-reexport");
    let d = definition(
        "rust-public-api",
        json!({"toolchain": tool("PROJECTIONS_RUST_NIGHTLY", "nightly"), "package": "facade"}),
        json!({"timeoutMs":300000,"environment":["HOME","RUSTUP_HOME","CARGO_HOME"],"network":false}),
    );
    let extract = || engine("normalize", json!({"extraction": collect(root, &d, true).unwrap()})).unwrap();
    copy(&fixture.join("before"), root, &["target", "Cargo.lock"]);
    let before = extract();
    fs::remove_dir_all(root).unwrap();
    copy(&fixture.join("after"), root, &["target", "Cargo.lock"]);
    let after = extract();
    let ids = |extraction: &serde_json::Value| -> Vec<String> {
        items(extraction, "entities")
            .iter()
            .map(|entity| entity["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(ids(&before), ids(&after));
    let entity = |extraction: &serde_json::Value, id: &str| {
        items(extraction, "entities")
            .iter()
            .find(|entity| entity["id"] == id)
            .cloned()
            .unwrap()
    };
    let limiter = entity(&after, "rust:facade::serve::Limiter");
    assert_eq!(limiter["kind"], "struct");
    // Its public path in the sibling, not the private module that defines it.
    assert_eq!(
        limiter["data"]["attributes"],
        json!([{"name": "reexportedFrom", "value": "facade_serve::Limiter"}])
    );
    assert_eq!(limiter["evidence"][0]["source"], "serve/src/limit.rs");
    assert!(after.get("metadata").and_then(|metadata| metadata.get("limitations")).is_none());

    let comparison = projections_cli::artifact::default_comparison(&before, &after, &json!({})).unwrap();
    let mut changed: Vec<(String, String)> = comparison["changes"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|change| change["collection"] == "entities")
        .map(|change| {
            let id = change["after"].get(0).unwrap_or(&change["before"][0]);
            (change["status"].as_str().unwrap().to_owned(), id.as_str().unwrap().to_owned())
        })
        .collect();
    changed.sort();
    assert_eq!(
        changed,
        [
            ("modified".to_owned(), "rust:facade::serve::Limiter".to_owned()),
            ("modified".to_owned(), "rust:facade::serve::Listener".to_owned()),
            ("modified".to_owned(), "rust:facade::serve::serve".to_owned()),
        ]
    );
    for (_, id) in &changed {
        let (mut was, now) = (entity(&before, id), entity(&after, id));
        was["data"]["attributes"] = now["data"]["attributes"].clone();
        assert_eq!(was["data"], now["data"], "{id} changed more than `reexportedFrom`");
    }

    // And api-compatibility finds nothing but that attribute changed.
    let verdicts = verdicts(&api_compatibility(&before, &after), &before, &after);
    assert_eq!(verdicts.len(), 3);
    for (label, level, rules) in verdicts {
        assert_eq!((level.as_str(), rules), ("compatible", vec!["attributes".to_owned()]), "{label}");
    }

    // A signature change inside the sibling is a change to the facade's API.
    let limit = root.join("serve/src/limit.rs");
    let source = fs::read_to_string(&limit).unwrap();
    let source = source
        .replace("open: usize", "open: usize, burst: usize")
        .replace("open < self.max", "open + burst < self.max");
    fs::write(&limit, source).unwrap();
    let changed = extract();
    assert_eq!(
        entity(&changed, "rust:facade::serve::Limiter::check")["data"]["signature"],
        "pub fn check(&self, open: usize, burst: usize) -> bool"
    );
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

/// rust-public-api on a crate whose trait implementations name a crate type
/// that doesn't implement them: rustdoc lists each under that type too, and
/// the extractor lists it once, under the type that implements it. Requires a
/// nightly toolchain (`PROJECTIONS_RUST_NIGHTLY`, default `nightly`).
#[test]
fn native_rust_public_api_lists_an_implementation_under_the_type_that_implements_it() {
    if !selected(&["PROJECTIONS_NATIVE_ECOSYSTEMS", "PROJECTIONS_NATIVE_RUST"]) {
        return;
    }
    let scratch = Scratch::new();
    let root = &scratch.0;
    copy(&fixtures("rust-public-api").join("impl-targets"), root, &["target", "Cargo.lock"]);
    let d = definition(
        "rust-public-api",
        json!({"toolchain": tool("PROJECTIONS_RUST_NIGHTLY", "nightly")}),
        json!({"timeoutMs":300000,"environment":["HOME","RUSTUP_HOME","CARGO_HOME"],"network":false}),
    );
    let extraction = collect(root, &d, true).unwrap();
    let implementations: Vec<(&str, &str)> = items(&extraction, "entities")
        .iter()
        .filter(|entity| entity["kind"] == "impl" && entity["data"]["contract"]["native"]["synthetic"] != true)
        .map(|entity| (entity["id"].as_str().unwrap(), entity["data"]["signature"].as_str().unwrap()))
        .collect();
    assert_eq!(
        implementations,
        [
            ("rust:routes::Nested: From<Router<S>>", "impl<S> From<Router<S>> for Nested<S>"),
            (
                "rust:routes::Router: From<Router<S>> for String",
                "impl<S> From<Router<S>> for String"
            ),
            (
                "rust:routes::Router: IntoIterator for &'a Router<S>",
                "impl<'a, S> IntoIterator for &'a Router<S>"
            ),
            (
                "rust:routes::Router: Mount<Nested<S>> for Box<Router<S>>",
                "impl<S> Mount<Nested<S>> for Box<Router<S>>"
            ),
        ]
    );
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

/// What the harness extractor in [`native_cargo_builds_a_harness_in_the_extractor_cache_and_never_takes_one_revisions_build_for_anothers`]
/// runs, with `LOG` where it notes, per revision, the revision's value, the harness's and the revision's own binary's
/// answers, whether Cargo found the registry crate `dep` fresh, and the target directory the runner gave it. The
/// harness is written in the extraction's temporary directory and its intermediate files go in the extractor cache's
/// build directory (`build.build-dir`), shared by every revision, while its binary goes in a target directory of its
/// own, so a concurrent extraction never replaces it before it runs.
const HARNESS: &str = r#"set -e
r=$(tr -d '\n' | sed -n 's/.*"root":"\([^"]*\)".*/\1/p')
h="$TMPDIR/harness"
mkdir -p "$h/src"
printf '[package]\nname = "harness"\nversion = "0.1.0"\nedition = "2021"\n\n[workspace]\n\n[dependencies]\nprobe = { path = "%s" }\n' "$r" > "$h/Cargo.toml"
echo 'fn main() { print!("{}", probe::value()); }' > "$h/src/main.rs"
fresh=$(cargo build --offline --manifest-path "$h/Cargo.toml" --config "build.build-dir=\"$PROJECTIONS_EXTRACTOR_CACHE/cargo-build\"" --target-dir "$TMPDIR/target" --message-format=json | grep -c '#dep@1.0.0".*"fresh":true' || true)
harness=$("$TMPDIR/target/debug/harness")
own=$(cd "$r" && cargo run -q --offline --locked)
expected=$(sed -n 's/.* + \([0-9]*\) }.*/\1/p' "$r/src/lib.rs")
echo "$expected $harness $own $fresh $CARGO_TARGET_DIR" >> 'LOG'
printf '%s' '{"protocolVersion":0,"schema":"graph/v0","entities":[],"relationships":[]}'
"#;

/// A custom extractor that compiles a harness against each revision's own crate, as one that asks the system's own
/// code would, following the pattern the extractor caches guide gives: the harness depends on the revision's crate by
/// its absolute path, which depends on a registry crate (vendored, so Cargo resolves offline), and its intermediate
/// files go in the extractor cache. It also runs the revision's own binary with `cargo run` in the revision, building
/// in the target directory the runner gives it. A sweep over three commits, the last the checkout's `HEAD` extracted
/// in place with files older than every copy's build, and then a comparison that builds a copy of its base before
/// `HEAD`, give each revision its own crate's answer both ways, and build the registry crate only for the first.
#[test]
fn native_cargo_builds_a_harness_in_the_extractor_cache_and_never_takes_one_revisions_build_for_anothers() {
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
    let git = |args: &[&str]| {
        let status = Command::new("git").args(args).current_dir(root).status().unwrap();
        assert!(status.success(), "git {args:?}");
    };
    git(&["init", "--template=", "--quiet"]);
    git(&["config", "user.email", "test@example.com"]);
    git(&["config", "user.name", "Test"]);
    let log = root.join(".git/seen.log");
    write(".projections/harness.sh", &HARNESS.replace("LOG", &log.to_string_lossy()));
    write(
        ".projections/harness.json",
        &serde_json::to_string(&json!({"id":"harness","renderer":"graph",
            "execution":{"environment":["HOME","RUSTUP_HOME","CARGO_HOME"],"timeoutMs":300000},
            "extractor":{"command":["/bin/sh",".projections/harness.sh"],"sources":[".projections/harness.sh"]}}))
        .unwrap(),
    );
    // The registry crate, outside every revision, where the revision's configuration sends Cargo for crates.io.
    let vendor = root.join(".git/vendor");
    fs::create_dir_all(vendor.join("dep-1.0.0/src")).unwrap();
    fs::write(
        vendor.join("dep-1.0.0/Cargo.toml"),
        "[package]\nname = \"dep\"\nversion = \"1.0.0\"\nedition = \"2021\"\n",
    )
    .unwrap();
    fs::write(vendor.join("dep-1.0.0/src/lib.rs"), "pub fn zero() -> u32 { 0 }\n").unwrap();
    fs::write(vendor.join("dep-1.0.0/.cargo-checksum.json"), r#"{"files":{}}"#).unwrap();
    write(
        ".cargo/config.toml",
        &format!(
            "[source.crates-io]\nreplace-with = \"vendored\"\n\n[source.vendored]\ndirectory = \"{}\"\n",
            vendor.display()
        ),
    );
    write(
        "Cargo.toml",
        "[package]\nname = \"probe\"\nversion = \"0.1.0\"\nedition = \"2021\"\n\n[workspace]\n\n[dependencies]\ndep = \"1\"\n",
    );
    write("src/main.rs", "fn main() { print!(\"{}\", probe::value()); }\n");
    write(".gitignore", "/target/\n");
    for value in 1..=3 {
        write("src/lib.rs", &format!("pub fn value() -> u32 {{ dep::zero() + {value} }}\n"));
        if value == 1 {
            let status = Command::new(tool("PROJECTIONS_CARGO", "cargo"))
                .args(["generate-lockfile", "--offline"])
                .current_dir(root)
                .status()
                .unwrap();
            assert!(status.success());
        }
        git(&["add", "-A"]);
        git(&["commit", "--quiet", "-m", &format!("value {value}")]);
    }
    // The checkout's files are older than any build a copy makes, as a checkout's usually are.
    for file in ["Cargo.toml", "Cargo.lock", "src/main.rs", "src/lib.rs"] {
        let status = Command::new("touch")
            .args(["-t", "202001010000"])
            .arg(root.join(file))
            .status()
            .unwrap();
        assert!(status.success());
    }
    let cache = root.join(".git/test-cache");
    let output = Command::new(env!("CARGO_BIN_EXE_projections"))
        .args([
            "explore",
            "--sweep",
            "--json",
            "--trust",
            "--last",
            "2",
            "--concurrency",
            "1",
            "-p",
            "harness",
        ])
        .current_dir(root)
        .env("PROJECTIONS_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    // Again, without the extraction cache: a comparison extracts its base, a copy, first, then HEAD in place.
    let output = Command::new(env!("CARGO_BIN_EXE_projections"))
        .args([
            "compare",
            "--json",
            "--trust",
            "--no-cache",
            "--definition",
            "head",
            "-p",
            "harness",
            "HEAD~2..HEAD",
        ])
        .current_dir(root)
        .env("PROJECTIONS_CACHE_DIR", &cache)
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    let seen: Vec<Vec<String>> = fs::read_to_string(&log)
        .unwrap()
        .lines()
        .map(|line| line.split(' ').map(str::to_owned).collect())
        .collect();
    assert_eq!(seen.len(), 5, "{seen:?}");
    assert_eq!((seen[3][0].as_str(), seen[4][0].as_str()), ("1", "3"), "{seen:?}");
    for cell in &seen {
        assert_eq!(
            (&cell[1], &cell[2]),
            (&cell[0], &cell[0]),
            "each revision's own crate answers: {cell:?}"
        );
    }
    let mut values: Vec<&str> = seen[..3].iter().map(|cell| cell[0].as_str()).collect();
    values.sort_unstable();
    assert_eq!(values, ["1", "2", "3"]);
    // The registry crate is built for the first revision only: every other one, a copy or the checkout, finds it fresh.
    let fresh: Vec<&str> = seen.iter().map(|cell| cell[3].as_str()).collect();
    assert_eq!(fresh, ["0", "1", "1", "1", "1"], "{seen:?}");
    assert!(
        Path::new(&seen[4][4]).starts_with(cache.join("toolchains/cargo-target")),
        "{seen:?}"
    );
    // The checkout's HEAD builds its own binary in a target directory Projections keeps, never the checkout's.
    let targets = cache.join("toolchains/cargo-target");
    let head = seen.iter().find(|cell| cell[0] == "3").unwrap();
    assert!(Path::new(&head[4]).starts_with(&targets), "{seen:?}");
    assert!(!root.join("target").exists());
}
