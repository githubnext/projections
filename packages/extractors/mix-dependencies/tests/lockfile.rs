//! `phoenix-app/v1` and `v2` are a Phoenix 1.7 application's `mix.exs` and
//! `mix.lock` a few releases apart, in the form `mix phx.new` and `mix deps.get`
//! write them (the lockfiles' checksums are placeholders): Phoenix and Bandit
//! move up a patch or minor version, LiveView reaches 1.0, the heroicons Git
//! dependency moves to a new tag, dns_cluster leaves and Oban arrives.
//! `umbrella` is an umbrella project whose web application depends on its core
//! one. Regenerate the golden extraction with
//! `PROJECTIONS_UPDATE_GOLDEN=1 cargo test -p projections-extractor-mix-dependencies`.

use projections_extractor_mix_dependencies::collect;
use projections_extractor_sdk::testing::{self, golden};
use projections_extractor_sdk::{Context, Diagnostic, Failed, Summaries, repository_files};
use serde_json::{Value, json};
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures").canonicalize().unwrap()
}

fn context(root: &str) -> Context {
    let files = repository_files(&fixtures()).unwrap();
    let definition = json!({"id": "mix", "extractor": "mix-dependencies", "inputs": {"root": root}});
    testing::context(&fixtures(), definition).with_files(files)
}

fn extract(root: &str) -> Value {
    testing::extract(&context(root), collect).unwrap()
}

fn entity<'a>(extraction: &'a Value, id: &str) -> Option<&'a Value> {
    extraction["entities"].as_array().unwrap().iter().find(|entity| entity["id"] == id)
}

fn edge<'a>(extraction: &'a Value, from: &str, to: &str) -> Option<&'a Value> {
    extraction["relationships"]
        .as_array()
        .unwrap()
        .iter()
        .find(|relationship| relationship["from"] == from && relationship["to"] == to)
}

#[test]
fn reads_a_phoenix_application_and_its_lockfile() {
    let extraction = extract("phoenix-app/v2");
    golden(&fixtures().join("phoenix-app.expected.json"), &extraction);
    let root = entity(&extraction, "project-root").unwrap();
    assert_eq!(root["label"], "shop");
    assert_eq!(root["data"], json!({"path": ".", "version": "0.2.0"}));
    // mix.exs declares the direct dependencies, with their requirements and environments.
    assert_eq!(
        edge(&extraction, "project-root", "package:phoenix").unwrap()["data"],
        json!({"version": "~> 1.7.18"})
    );
    assert_eq!(
        edge(&extraction, "project-root", "package:floki").unwrap()["data"],
        json!({"version": ">= 0.30.0", "only": ["test"]})
    );
    // What each Hex package depends on comes from the lockfile; plug is only transitive.
    assert!(edge(&extraction, "project-root", "package:plug").is_none());
    assert_eq!(
        edge(&extraction, "package:phoenix", "package:plug").unwrap()["data"],
        json!({"version": "~> 1.14"})
    );
    // An optional dependency is drawn when it is locked, and marked; one that isn't locked is left out.
    assert_eq!(
        edge(&extraction, "package:phoenix", "package:jason").unwrap()["data"],
        json!({"version": "~> 1.0", "optional": true})
    );
    assert!(entity(&extraction, "package:plug_cowboy").is_none());
    assert_eq!(
        entity(&extraction, "package:telemetry").unwrap()["data"],
        json!({"version": "1.2.1", "source": "hexpm", "managers": ["rebar3"]})
    );
    assert_eq!(extraction["metadata"]["unresolved"], json!([]));
}

#[test]
fn a_git_dependency_keeps_its_commit_and_tag() {
    let (before, after) = (extract("phoenix-app/v1"), extract("phoenix-app/v2"));
    let heroicons = |extraction: &Value| entity(extraction, "package:heroicons").unwrap()["data"].clone();
    assert_eq!(
        heroicons(&after),
        json!({"source": "git+https://github.com/tailwindlabs/heroicons.git", "revision": "0435d4ca364a608cc75e2f8683d374e55abbae26", "tag": "v2.2.0"})
    );
    assert_ne!(heroicons(&before), heroicons(&after));
    assert_eq!(edge(&after, "project-root", "package:heroicons").unwrap()["data"], json!({}));
}

#[test]
fn an_upgrade_is_one_modified_package_whose_version_changes() {
    let (before, after) = (extract("phoenix-app/v1"), extract("phoenix-app/v2"));
    let version = |extraction: &Value, id: &str| entity(extraction, id).unwrap()["data"]["version"].clone();
    assert_eq!(version(&before, "package:phoenix_live_view"), "0.20.17");
    // A major release (0.x to 1.0) is the same package: Mix locks one version of each.
    assert_eq!(version(&after, "package:phoenix_live_view"), "1.0.1");
    assert_eq!(version(&before, "package:bandit"), "1.5.7");
    assert_eq!(version(&after, "package:bandit"), "1.6.1");
    assert!(entity(&before, "package:dns_cluster").is_some() && entity(&after, "package:dns_cluster").is_none());
    assert!(entity(&after, "package:oban").is_some() && entity(&before, "package:oban").is_none());
    assert_eq!(
        edge(&before, "project-root", "package:phoenix_live_view").unwrap()["data"]["version"],
        "~> 0.20.2"
    );
}

#[test]
fn an_umbrellas_applications_are_projects_and_depend_on_each_other() {
    let extraction = extract("umbrella");
    // The root declares nothing of its own, so it isn't drawn.
    assert!(entity(&extraction, "project-root").is_none());
    let web = entity(&extraction, "project:harbor_web").unwrap();
    assert_eq!(web["data"], json!({"path": "apps/web", "version": "0.1.0"}));
    assert_eq!(
        edge(&extraction, "project:harbor_web", "project:harbor").unwrap()["data"],
        json!({})
    );
    assert!(edge(&extraction, "project:harbor", "package:ecto_sql").is_some());
    assert!(edge(&extraction, "project:harbor_web", "package:phoenix").is_some());
    assert!(entity(&extraction, "package:harbor").is_none());
}

#[test]
fn a_revision_without_the_project_is_absent() {
    let cx = context("phoenix-app/v3");
    let extraction = testing::extract(&cx, collect).unwrap();
    assert_eq!(extraction["presence"], "absent");
    assert_eq!(extraction["missingInputs"], json!(["phoenix-app/v3/mix.exs"]));
}

#[test]
fn a_path_dependency_wins_over_a_stale_lock_entry_of_its_name() {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    std::fs::write(
        root.join("mix.exs"),
        "defmodule App.MixProject do\n  def project do\n    [app: :app, deps: deps()]\n  end\n\n  defp deps do\n    [{:shared, path: \"../shared\"}, {:jason, \"~> 1.4\"}]\n  end\nend\n",
    )
    .unwrap();
    // shared was a Hex package before it moved into the repository; its lock entry stayed behind.
    std::fs::write(
        root.join("mix.lock"),
        "%{\n  \"jason\": {:hex, :jason, \"1.4.4\", \"a\", [:mix], [], \"hexpm\", \"b\"},\n  \"shared\": {:hex, :shared, \"0.3.0\", \"c\", [:mix], [], \"hexpm\", \"d\"},\n}\n",
    )
    .unwrap();
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "mix", "extractor": "mix-dependencies", "inputs": {}});
    let extraction = testing::extract(&testing::context(root, definition).with_files(files), collect).unwrap();
    assert_eq!(
        entity(&extraction, "package:shared").unwrap()["data"],
        json!({"source": "../shared"})
    );
    assert!(edge(&extraction, "project-root", "package:shared").is_some());
    // Not kept as a locked package nothing declared reaches, either.
    assert_eq!(edge(&extraction, "project-root", "package:shared").unwrap()["data"], json!({}));
}

/// Extracts a project from `mix.exs` and `mix.lock` written in a scratch directory.
fn scratch(manifest: &str, lockfile: &str) -> Value {
    try_scratch(manifest, lockfile).unwrap()
}

/// [`scratch`], failing as the extractor does.
fn try_scratch(manifest: &str, lockfile: &str) -> anyhow::Result<Value> {
    let directory = tempfile::tempdir().unwrap();
    let root = directory.path();
    std::fs::write(root.join("mix.exs"), manifest).unwrap();
    std::fs::write(root.join("mix.lock"), lockfile).unwrap();
    let files = repository_files(root).unwrap();
    let definition = json!({"id": "mix", "extractor": "mix-dependencies", "inputs": {}});
    testing::extract(&testing::context(root, definition).with_files(files), collect)
}

const BCRYPT_ONLY: &str = "defmodule App.MixProject do\n  def project do\n    [app: :app, deps: deps()]\n  end\n\n  defp deps do\n    [{:bcrypt_elixir, \"~> 3.0\"}]\n  end\nend\n";

#[test]
fn a_stale_lock_entry_is_no_dependency_of_the_project() {
    // bcrypt_elixir stopped depending on comeonin; comeonin's lock entry stayed behind, and mix.exs never declared it.
    let extraction = scratch(
        BCRYPT_ONLY,
        "%{\n  \"bcrypt_elixir\": {:hex, :bcrypt_elixir, \"3.3.0\", \"a\", [:mix], [], \"hexpm\", \"b\"},\n  \"comeonin\": {:hex, :comeonin, \"5.5.0\", \"c\", [:mix], [], \"hexpm\", \"d\"},\n}\n",
    );
    assert!(entity(&extraction, "package:comeonin").is_none());
    assert!(edge(&extraction, "project-root", "package:comeonin").is_none());
    assert_eq!(extraction["metadata"]["stale"], json!(["comeonin"]));
    assert!(edge(&extraction, "project-root", "package:bcrypt_elixir").is_some());
}

#[test]
fn with_a_git_dependency_unreached_lock_entries_are_unreferenced_not_direct() {
    // A Git dependency's own dependencies aren't in mix.lock's entry for it, so a package nothing declared reaches
    // may be one of them: it stays, unconnected.
    let manifest = BCRYPT_ONLY.replace(
        "[{:bcrypt_elixir, \"~> 3.0\"}]",
        "[{:bcrypt_elixir, \"~> 3.0\"}, {:icons, github: \"acme/icons\"}]",
    );
    let extraction = scratch(
        &manifest,
        "%{\n  \"bcrypt_elixir\": {:hex, :bcrypt_elixir, \"3.3.0\", \"a\", [:mix], [], \"hexpm\", \"b\"},\n  \"comeonin\": {:hex, :comeonin, \"5.5.0\", \"c\", [:mix], [], \"hexpm\", \"d\"},\n  \"icons\": {:git, \"https://github.com/acme/icons.git\", \"0435d4ca\", []},\n}\n",
    );
    assert_eq!(entity(&extraction, "package:comeonin").unwrap()["data"]["unreferenced"], true);
    assert!(
        extraction["relationships"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["to"] != "package:comeonin"),
        "nothing depends on an unreferenced package"
    );
    assert!(extraction["metadata"].get("stale").is_none());
}

#[test]
fn without_every_declaration_read_unreached_lock_entries_are_kept_unreferenced() {
    // shared, outside the project, isn't read: what it needs (jason) is reached from nothing, but may be installed.
    let manifest = BCRYPT_ONLY.replace(
        "[{:bcrypt_elixir, \"~> 3.0\"}]",
        "[{:bcrypt_elixir, \"~> 3.0\"}, {:shared, path: \"../shared\"}]",
    );
    let lockfile = "%{\n  \"bcrypt_elixir\": {:hex, :bcrypt_elixir, \"3.3.0\", \"a\", [:mix], [], \"hexpm\", \"b\"},\n  \"jason\": {:hex, :jason, \"1.4.4\", \"c\", [:mix], [], \"hexpm\", \"d\"},\n}\n";
    let extraction = scratch(&manifest, lockfile);
    assert_eq!(entity(&extraction, "package:jason").unwrap()["data"]["unreferenced"], true);
    assert!(edge(&extraction, "project-root", "package:jason").is_none());
    assert!(extraction["metadata"].get("stale").is_none());
    // A lockfile without its mix.exs declares nothing that was read: every package stays, none hangs from the root.
    let directory = tempfile::tempdir().unwrap();
    std::fs::write(directory.path().join("mix.lock"), lockfile).unwrap();
    let files = repository_files(directory.path()).unwrap();
    let definition = json!({"id": "mix", "extractor": "mix-dependencies", "inputs": {}});
    let alone = testing::extract(&testing::context(directory.path(), definition).with_files(files), collect).unwrap();
    assert_eq!(entity(&alone, "package:jason").unwrap()["data"]["unreferenced"], true);
    assert_eq!(entity(&alone, "package:bcrypt_elixir").unwrap()["data"]["unreferenced"], true);
    assert!(
        alone["relationships"]
            .as_array()
            .unwrap()
            .iter()
            .all(|r| r["from"] != "project-root")
    );
}

#[test]
fn a_lockfile_mix_cant_have_written_fails_at_its_line() {
    let error = try_scratch(BCRYPT_ONLY, "%{\n  \"bcrypt_elixir\": {:hex, :bcrypt_elixir},\n}\n").unwrap_err();
    // Its summary is the built-in's own words; what's wrong with the lockfile is its first error, at its line.
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "The lockfile isn't one Mix writes: fix it, or run mix deps.get to rewrite it"
    );
    assert_eq!(
        failed.first,
        Some(Diagnostic::new("bcrypt_elixir has no version").at("mix.lock", Some(2)))
    );
}
