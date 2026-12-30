//! The projection folder layout (`.github/projections/<id>/projection.json`),
//! the deprecated flat layout it replaces, `projections migrate`, what
//! `projections list` finds with and without definitions, and what an earlier
//! CLI says of a repository that uses a newer layout or format.

mod support;

use serde_json::Value;
use std::{
    fs,
    path::Path,
    process::{Command, Output},
};

fn git(root: &Path, args: &[&str]) -> String {
    let output = Command::new("git")
        .args(["-c", "core.hooksPath=/dev/null", "-c", "commit.gpgsign=false"])
        .args(args)
        .current_dir(root)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap();
    assert!(
        output.status.success(),
        "git {args:?}: {}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    String::from_utf8(output.stdout).unwrap()
}

fn repository() -> tempfile::TempDir {
    let root = tempfile::tempdir().unwrap();
    git(root.path(), &["init", "--template=", "--quiet"]);
    git(root.path(), &["config", "user.name", "Layout fixture"]);
    git(root.path(), &["config", "user.email", "layout@example.invalid"]);
    fs::create_dir_all(root.path().join("src")).unwrap();
    fs::write(root.path().join("src/index.ts"), "export {}\n").unwrap();
    root
}

fn write(root: &Path, path: &str, text: &str) {
    let path = root.join(path);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(path, text).unwrap();
}

fn definition(id: &str) -> String {
    format!(r#"{{"id": "{id}", "extractor": "repository-map", "renderer": "file-packing"}}"#)
}

fn cli(cwd: &Path, args: &[&str]) -> Output {
    crate::support::projections()
        .args(args)
        .current_dir(cwd)
        .env("GIT_CONFIG_GLOBAL", "/dev/null")
        .output()
        .unwrap()
}

/// Standard output and standard error of a command that must succeed.
fn succeed(output: Output) -> (String, String) {
    assert!(
        output.status.success(),
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    (String::from_utf8(output.stdout).unwrap(), String::from_utf8(output.stderr).unwrap())
}

/// `list --json`'s document and standard error; it fails when a definition file is invalid.
fn listed(root: &Path) -> (Value, String) {
    let output = cli(root, &["list", "--json"]);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(output.status.success(), document["invalid"] == serde_json::json!([]), "{document}");
    (document, String::from_utf8(output.stderr).unwrap())
}

fn ids(list: &Value) -> Vec<&str> {
    list["projections"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect()
}

#[test]
fn both_layouts_are_discovered_and_only_the_flat_one_is_warned_of() {
    let repo = repository();
    let root = repo.path();
    write(root, ".github/projections/folder/projection.json", &definition("folder"));
    write(root, ".github/projections/flat.json", &definition("flat"));
    write(
        root,
        ".github/projections/environment.json",
        r#"{"format": "projections.environment", "version": 0}"#,
    );
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let (list, stderr) = listed(root);
    assert_eq!(ids(&list), ["flat", "folder"]);
    assert_eq!(list["invalid"], serde_json::json!([]));
    assert!(
        stderr.contains(
            "warning: .github/projections/flat.json uses the flat projection layout, which is deprecated and will stop being read in a future release: run `projections migrate` to move it to .github/projections/flat/projection.json"
        ),
        "{stderr}"
    );
    assert_eq!(stderr.matches("flat projection layout").count(), 1, "{stderr}");
    assert!(!stderr.contains("folder"), "{stderr}");
}

#[test]
fn several_flat_definitions_are_warned_of_once_whichever_projection_a_command_names() {
    let repo = repository();
    let root = repo.path();
    for id in ["one", "two", "three"] {
        write(root, &format!(".github/projections/{id}.json"), &definition(id));
    }
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let (_, stderr) = listed(root);
    assert_eq!(stderr.matches("flat projection layout").count(), 1, "{stderr}");
    assert!(
        stderr.contains(
            "warning: .github/projections/one.json and 2 other files each uses the flat projection layout, which is deprecated and will stop being read in a future release: run `projections migrate`"
        ),
        "{stderr}"
    );
    let output = cli(root, &["check", "-p", "two"]);
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert_eq!(stderr.matches("flat projection layout").count(), 1, "{stderr}");
}

#[test]
fn a_projection_in_both_layouts_is_an_error_not_a_choice() {
    let repo = repository();
    let root = repo.path();
    write(root, ".github/projections/map/projection.json", &definition("map"));
    write(root, ".github/projections/map.json", &definition("map"));
    write(root, ".github/projections/other/projection.json", &definition("other"));
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let (list, _) = listed(root);
    assert_eq!(ids(&list), ["other"]);
    let invalid = &list["invalid"][0];
    assert_eq!(invalid["id"], "map");
    assert_eq!(invalid["path"], ".github/projections/map.json");
    let message = invalid["diagnostics"][0]["message"].as_str().unwrap();
    assert!(
        message.starts_with(
            "Projection map is defined in both layouts: .github/projections/map/projection.json and the deprecated flat .github/projections/map.json"
        ),
        "{message}"
    );
    let output = cli(root, &["show", "-p", "map", "--json"]);
    assert!(!output.status.success());
}

#[test]
fn a_folder_names_its_projection() {
    let repo = repository();
    let root = repo.path();
    write(root, ".github/projections/map/projection.json", &definition("plan"));
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let (list, _) = listed(root);
    assert_eq!(list["invalid"][0]["id"], "map");
    assert!(
        list["invalid"][0]["diagnostics"][0]["message"]
            .as_str()
            .unwrap()
            .contains("a projection's folder is named after its ID"),
        "{list}"
    );
}

#[test]
fn rules_are_found_in_the_folder_and_the_flat_layout() {
    let repo = repository();
    let root = repo.path();
    let rules = "format: projections.rules\nversion: 0\nrules: []\n";
    write(root, ".github/projections/folder/projection.json", &definition("folder"));
    write(root, ".github/projections/folder/rules.yaml", rules);
    write(root, ".github/projections/flat.json", &definition("flat"));
    write(root, ".github/projections/flat.rules.yaml", rules);
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    for (id, path) in [
        ("folder", ".github/projections/folder/rules.yaml"),
        ("flat", ".github/projections/flat.rules.yaml"),
    ] {
        let output = cli(root, &["enforce", "-p", id, "--json"]);
        let stdout = String::from_utf8_lossy(&output.stdout);
        assert!(stdout.contains(path), "{id}: {stdout}{}", String::from_utf8_lossy(&output.stderr));
    }
}

#[test]
fn migrate_moves_flat_projections_with_git_mv_once_and_dry_runs_change_nothing() {
    let repo = repository();
    let root = repo.path();
    // A definition laid out one key to a line, as one usually is: Git finds a rename by how much of the file stays the
    // same, and rewriting the comparator's path changes one line of it. Written on a single line, the definition kept
    // only half of itself, right at Git's threshold, so one Git found the rename and another didn't.
    write(
        root,
        ".github/projections/map.json",
        r#"{
  "id": "map",
  "title": "Repository map",
  "description": "Every file in the repository, packed by folder and sized by its lines.",
  "extractor": "repository-map",
  "renderer": "file-packing",
  "comparator": ".github/projections/map.comparator.yaml"
}
"#,
    );
    write(
        root,
        ".github/projections/map.rules.yaml",
        "format: projections.rules\nversion: 0\nrules: []\n",
    );
    write(
        root,
        ".github/projections/map.comparator.yaml",
        "format: projections.comparator\nversion: 0\n",
    );
    write(root, ".github/projections/kept/projection.json", &definition("kept"));
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);

    let (dry, _) = succeed(cli(root, &["migrate", "--dry-run"]));
    assert!(
        dry.contains("Would move .github/projections/map.json -> .github/projections/map/projection.json"),
        "{dry}"
    );
    assert!(
        dry.contains("Would move .github/projections/map.rules.yaml -> .github/projections/map/rules.yaml"),
        "{dry}"
    );
    assert!(root.join(".github/projections/map.json").is_file());
    assert_eq!(git(root, &["status", "--porcelain"]), "");

    let (moved, _) = succeed(cli(root, &["migrate", "--json"]));
    let moved: Value = serde_json::from_str(&moved).unwrap();
    assert_eq!(moved["written"], true);
    assert_eq!(moved["projections"][0]["id"], "map");
    // Staged as renames, so history follows.
    let status = git(root, &["status", "--porcelain"]);
    assert!(
        status.contains("R  .github/projections/map.json -> .github/projections/map/projection.json"),
        "{status}"
    );
    assert!(!status.contains("RM "), "{status}");
    assert!(
        status.contains("R  .github/projections/map.rules.yaml -> .github/projections/map/rules.yaml"),
        "{status}"
    );
    let definition: Value =
        serde_json::from_str(&fs::read_to_string(root.join(".github/projections/map/projection.json")).unwrap()).unwrap();
    assert_eq!(definition["comparator"], ".github/projections/map/comparator.yaml");

    let (again, _) = succeed(cli(root, &["migrate"]));
    assert!(again.starts_with("Nothing to migrate"), "{again}");
    let (list, stderr) = listed(root);
    assert_eq!(ids(&list), ["kept", "map"]);
    assert!(!stderr.contains("deprecated"), "{stderr}");
}

#[test]
fn migrate_works_in_a_nested_project() {
    let repo = repository();
    let root = repo.path();
    write(root, ".github/projections/whole.json", &definition("whole"));
    write(root, "packages/app/src/index.ts", "export {}\n");
    write(
        root,
        "packages/app/.github/projections/app.json",
        r#"{"id": "app", "extractor": "repository-map", "renderer": "file-packing", "comparator": {"file": ".github/projections/app.comparator.yaml"}}"#,
    );
    write(
        root,
        "packages/app/.github/projections/app.comparator.yaml",
        "format: projections.comparator\nversion: 0\n",
    );
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    succeed(cli(root, &["-C", "packages/app", "migrate"]));
    let definition: Value =
        serde_json::from_str(&fs::read_to_string(root.join("packages/app/.github/projections/app/projection.json")).unwrap()).unwrap();
    // Still relative to the nested project.
    assert_eq!(definition["comparator"]["file"], ".github/projections/app/comparator.yaml");
    assert!(root.join("packages/app/.github/projections/app/comparator.yaml").is_file());
    // The repository's root project is another project, left as it is.
    assert!(root.join(".github/projections/whole.json").is_file());
}

/// The message of a repository's only invalid definition file, as `list --json` lists it.
fn only_invalid(list: &Value) -> (&str, &str) {
    let invalid = list["invalid"].as_array().unwrap();
    assert_eq!(invalid.len(), 1, "{list}");
    (
        invalid[0]["id"].as_str().unwrap(),
        invalid[0]["diagnostics"][0]["message"].as_str().unwrap(),
    )
}

#[test]
fn a_newer_layout_says_to_upgrade_rather_than_defining_nothing() {
    let repo = repository();
    let root = repo.path();
    // A later layout: the projection's folder holds its definition under another name.
    write(
        root,
        ".github/projections/services/projection.yaml",
        "id: services\nextractor: repository-map\nrenderer: file-packing\n",
    );
    write(root, ".github/projections/services/extract.mjs", "export {}\n");
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let (list, _) = listed(root);
    assert_eq!(ids(&list), Vec::<&str>::new());
    let (id, message) = only_invalid(&list);
    assert_eq!(id, "services");
    assert!(
        message.starts_with(
            ".github/projections/services/projection.yaml is a projection definition in a newer layout than this Projections CLI"
        ),
        "{message}"
    );
    assert!(
        message.contains("this repository uses a newer version of Projections. Upgrade the CLI: "),
        "{message}"
    );
    assert!(message.contains("docs/agents/install.md"), "{message}");
    // The repository authors projections, so the built-in defaults don't stand in for them.
    assert_eq!(list["defaults"], false);
    let output = cli(root, &["list"]);
    let text = String::from_utf8_lossy(&output.stdout);
    assert!(
        text.contains("  services: invalid: .github/projections/services/projection.yaml:1:1: "),
        "{text}"
    );
    assert!(!text.contains("defaults apply"), "{text}");
    // Naming it says the same, instead of that nothing defines it.
    let output = cli(root, &["show", "-p", "services"]);
    assert!(!output.status.success());
    let stderr = String::from_utf8_lossy(&output.stderr);
    assert!(stderr.contains("newer layout"), "{stderr}");
}

#[test]
fn a_newer_definition_format_says_to_upgrade_rather_than_that_it_is_invalid() {
    let repo = repository();
    let root = repo.path();
    write(
        root,
        ".github/projections/map/projection.json",
        r#"{"$schema": "https://schemas.projections.githubnext.com/definition/v1.json", "id": "map", "extractor": "repository-map", "renderer": "file-packing", "layers": ["a later field"]}"#,
    );
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let (list, _) = listed(root);
    let (id, message) = only_invalid(&list);
    assert_eq!(id, "map");
    assert!(
        message.starts_with(".github/projections/map/projection.json is a projection definition in a newer format (definition v1)"),
        "{message}"
    );
    assert!(!message.contains("layers"), "{message}");
}

#[test]
fn folders_without_any_definition_are_warned_of_when_nothing_is_defined() {
    let repo = repository();
    let root = repo.path();
    write(root, ".github/projections/services/extract.mjs", "export {}\n");
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let (list, stderr) = listed(root);
    assert_eq!(list["invalid"], serde_json::json!([]));
    assert!(
        stderr.contains("projections: warning: .github/projections/services/ holds no projection.json this CLI"),
        "{stderr}"
    );
    assert!(
        stderr.contains("If this repository uses a newer version of Projections, upgrade the CLI: "),
        "{stderr}"
    );
    // Once something is defined, a folder of other files is just that.
    write(root, ".github/projections/files/projection.json", &definition("files"));
    let (_, stderr) = listed(root);
    assert!(!stderr.contains("holds no projection.json"), "{stderr}");
}

#[test]
fn a_newer_layout_s_projection_is_not_taken_from_an_older_layout_beside_it() {
    let repo = repository();
    let root = repo.path();
    write(root, ".github/projections/map.json", &definition("map"));
    write(root, ".github/projections/map/projection.yaml", "id: map\n");
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let (list, _) = listed(root);
    assert_eq!(ids(&list), Vec::<&str>::new());
    let (id, message) = only_invalid(&list);
    assert_eq!(id, "map");
    assert!(message.contains("newer layout"), "{message}");
    let output = cli(root, &["show", "-p", "map"]);
    assert!(!output.status.success());
    assert!(String::from_utf8_lossy(&output.stderr).contains("newer layout"));
}

#[test]
fn a_newer_format_without_this_format_s_id_still_counts_as_defined() {
    let repo = repository();
    let root = repo.path();
    write(
        root,
        ".github/projections/map/projection.json",
        r#"{"$schema": "https://schemas.projections.githubnext.com/definition/v1.json", "name": "map"}"#,
    );
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let (list, _) = listed(root);
    assert_eq!(list["defaults"], false);
    let (id, message) = only_invalid(&list);
    assert_eq!(id, "map");
    assert!(message.contains("newer format (definition v1)"), "{message}");
    let output = cli(root, &["check"]);
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr)
    );
    assert!(!said.contains("defines no projections"), "{said}");
    assert!(said.contains("newer format"), "{said}");
}

const WORKFLOW: &str = "name: CI\non: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n    steps:\n      - run: echo hi\n";

fn built_in_ids(list: &Value) -> Vec<&str> {
    list["builtIns"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect()
}

#[test]
fn list_shows_the_built_ins_that_apply_without_any_definition() {
    let repo = repository();
    let root = repo.path();
    write(root, ".github/workflows/ci.yml", WORKFLOW);
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let (list, _) = listed(root);
    assert_eq!(list["defaults"], true);
    assert_eq!(ids(&list), Vec::<&str>::new());
    assert_eq!(built_in_ids(&list), ["github-actions-jobs-ci"]);
    assert_eq!(list["builtIns"][0]["extractor"], "github-actions-jobs");
    let (text, _) = succeed(cli(root, &["list"]));
    assert!(text.starts_with("This repository defines no projections yet.\n"), "{text}");
    assert!(
        text.contains(
            "Built-in projections that apply here and aren't defined yet (show one in the viewer with projections view show -p <id>"
        ),
        "{text}"
    );
    assert!(
        text.contains("  github-actions-jobs-ci: GitHub Actions jobs: ci.yml (built-in extractor github-actions-jobs; renderer github-actions; found `.github/workflows/ci.yml`)"),
        "{text}"
    );
}

#[test]
fn list_marks_what_is_defined_and_leaves_out_built_ins_already_defined() {
    let repo = repository();
    let root = repo.path();
    write(root, ".github/workflows/ci.yml", WORKFLOW);
    write(root, ".github/projections/files/projection.json", &definition("files"));
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let (list, _) = listed(root);
    assert_eq!(list["defaults"], false);
    assert_eq!(ids(&list), ["files"]);
    assert_eq!(list["projections"][0]["source"], "defined");
    assert_eq!(built_in_ids(&list), ["github-actions-jobs-ci"]);
    let (text, _) = succeed(cli(root, &["list"]));
    assert!(text.contains("  files: files (renderer file-packing)\n"), "{text}");
    assert!(text.contains("(draw one with projections show -p <id> --png FILE;"), "{text}");
    // Explore reads only the working tree, so another revision lists no built-ins.
    let output = cli(root, &["list", "--revision", "HEAD", "--json"]);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert!(document.get("builtIns").is_none(), "{document}");
    // A definition with a built-in's ID is that projection, so the built-in isn't listed again.
    write(
        root,
        ".github/projections/github-actions-jobs-ci/projection.json",
        &definition("github-actions-jobs-ci"),
    );
    let (list, _) = listed(root);
    assert_eq!(ids(&list), ["files", "github-actions-jobs-ci"]);
    assert_eq!(built_in_ids(&list), Vec::<&str>::new());
}

#[test]
fn list_marks_built_in_defaults_at_any_revision_and_leaves_out_built_ins_defined_invalidly() {
    let repo = repository();
    let root = repo.path();
    write(root, "package.json", r#"{"name": "app", "version": "1.0.0"}"#);
    write(root, ".github/workflows/ci.yml", WORKFLOW);
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    // A commit without definition files lists the built-in default, at any revision.
    let output = cli(root, &["list", "--revision", "HEAD", "--json"]);
    let document: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(ids(&document), ["workspace-dependencies"]);
    assert_eq!(document["projections"][0]["source"], "default");
    let (text, _) = succeed(cli(root, &["list"]));
    assert!(text.contains("(renderer dependencies; built-in default)"), "{text}");
    assert!(!text.contains("No built-in projection applies"), "{text}");
    // An invalid definition of a built-in's ID is that projection, so the built-in isn't offered beside it.
    write(
        root,
        ".github/projections/github-actions-jobs-ci/projection.json",
        r#"{"id": "github-actions-jobs-ci"}"#,
    );
    let (list, _) = listed(root);
    assert_eq!(list["invalid"][0]["id"], "github-actions-jobs-ci");
    assert_eq!(built_in_ids(&list), ["workspace-dependencies"]);
}

/// A projection `map` whose definition has a title and a noun, committed with `catalogs` (`(locale file, text)`) in its
/// `messages` folder.
fn translated(catalogs: &[(&str, &str)]) -> tempfile::TempDir {
    let repo = repository();
    let root = repo.path();
    write(
        root,
        ".github/projections/map/projection.json",
        r#"{"id": "map", "title": "Map", "extractor": "repository-map", "renderer": "file-packing",
            "presentation": {"noun": {"singular": "file", "plural": "files"}}}"#,
    );
    for (name, text) in catalogs {
        write(root, &format!(".github/projections/map/messages/{name}"), text);
    }
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    repo
}

/// The saved extraction of projection `map` at the working tree.
fn shown(root: &Path) -> Value {
    serde_json::from_str(&succeed(cli(root, &["show", "-p", "map", "--json"])).0).unwrap()
}

#[test]
fn catalogs_are_recorded_with_the_definition_outside_its_digest() {
    let spanish = r#"{"/title": "Mapa", "/presentation/noun": {"forms": {"one": "archivo", "other": "archivos"}, "gender": "masculine"}}"#;
    let repo = translated(&[
        ("es.json", spanish),
        ("pt-BR.json", r#"{"/title": "Mapa", "kit.summary.none": "Nada"}"#),
    ]);
    let root = repo.path();
    let document = shown(root);
    assert_eq!(
        document["provenance"]["definitionCatalogs"],
        serde_json::json!({"es": serde_json::from_str::<Value>(spanish).unwrap(),
            "pt-BR": {"/title": "Mapa", "kit.summary.none": "Nada"}})
    );
    // Words never keep two extractions from being compared: without its catalogs, the definition digests the same.
    fs::remove_dir_all(root.join(".github/projections/map/messages")).unwrap();
    let untranslated = shown(root);
    assert_eq!(untranslated["provenance"].get("definitionCatalogs"), None, "{untranslated}");
    assert_eq!(
        untranslated["provenance"]["definitionDigest"],
        document["provenance"]["definitionDigest"]
    );
}

#[test]
fn a_catalog_that_does_not_fit_its_definition_makes_it_invalid() {
    for (name, text, message) in [
        ("fr.json", r#"{"/description": "Carte"}"#, "names no text the definition has"),
        (
            "fr.json",
            r#"{"/presentation/noun": {"forms": {"one": "fichier"}}}"#,
            "has no other",
        ),
        ("fr.json", r#"{"/presentation/noun": "fichiers"}"#, "is a noun"),
        ("french.json", "{}", "isn't named after a BCP 47 locale tag"),
        ("iw.json", "{}", "use he.json"),
    ] {
        let repo = translated(&[(name, text)]);
        let (list, _) = listed(repo.path());
        let (id, said) = only_invalid(&list);
        assert_eq!(id, "map");
        assert!(said.contains(message), "{name}: {said}");
        assert_eq!(
            list["invalid"][0]["path"],
            format!(".github/projections/map/messages/{name}"),
            "{list}"
        );
    }
}

#[test]
fn a_catalog_that_is_not_utf_8_makes_its_definition_invalid() {
    let repo = translated(&[]);
    let root = repo.path();
    fs::create_dir_all(root.join(".github/projections/map/messages")).unwrap();
    fs::write(
        root.join(".github/projections/map/messages/fr.json"),
        b"{\"/title\": \"Carte \xff\"}",
    )
    .unwrap();
    let (list, _) = listed(root);
    let (id, said) = only_invalid(&list);
    assert_eq!(id, "map");
    assert!(said.contains("isn't UTF-8 text"), "{said}");
}

#[test]
fn a_catalog_git_skips_is_refused_as_a_symlink_on_windows_is() {
    // A gitlink is a special entry Git lists but nothing materializes, on every platform, as a symlink is on Windows.
    let repo = translated(&[]);
    let root = repo.path();
    let head = String::from_utf8(
        std::process::Command::new("git")
            .args(["rev-parse", "HEAD"])
            .current_dir(root)
            .output()
            .unwrap()
            .stdout,
    )
    .unwrap();
    // Checked out, a submodule is a directory.
    fs::create_dir_all(root.join(".github/projections/map/messages/fr.json")).unwrap();
    let entry = format!("160000,{},.github/projections/map/messages/fr.json", head.trim());
    git(root, &["update-index", "--add", "--cacheinfo", &entry]);
    let (list, _) = listed(root);
    let (id, said) = only_invalid(&list);
    assert_eq!(id, "map");
    assert!(said.contains("not a symlink or another special entry"), "{said}");
}

#[cfg(unix)]
#[test]
fn a_symlinked_catalog_or_catalogs_folder_is_refused() {
    let repo = translated(&[]);
    let root = repo.path();
    write(root, "elsewhere/fr.json", r#"{"/title": "Carte"}"#);
    std::os::unix::fs::symlink(root.join("elsewhere"), root.join(".github/projections/map/messages")).unwrap();
    let (list, _) = listed(root);
    assert!(only_invalid(&list).1.contains("not a file or a symlink"), "{list}");
    fs::remove_file(root.join(".github/projections/map/messages")).unwrap();
    fs::create_dir(root.join(".github/projections/map/messages")).unwrap();
    std::os::unix::fs::symlink(
        root.join("elsewhere/fr.json"),
        root.join(".github/projections/map/messages/fr.json"),
    )
    .unwrap();
    let (list, _) = listed(root);
    assert!(only_invalid(&list).1.contains("must be a regular file, not a symlink"), "{list}");
}

#[test]
fn a_translation_leaves_the_digest_of_an_extractor_whose_sources_hold_its_folder() {
    let repo = repository();
    let root = repo.path();
    let folder = ".github/projections/probe";
    write(
        root,
        &format!("{folder}/projection.json"),
        &serde_json::json!({"id": "probe", "title": "Probe", "renderer": "graph",
            "extractor": {"command": ["node", format!("{folder}/extract.mjs")], "sources": [folder]}})
        .to_string(),
    );
    write(
        root,
        &format!("{folder}/extract.mjs"),
        "process.stdout.write(JSON.stringify({protocolVersion: 0, schema: 'graph/v0', entities: [], relationships: []}))\n",
    );
    write(root, &format!("{folder}/messages/es.json"), r#"{"/title": "Sonda"}"#);
    git(root, &["add", "-A"]);
    git(root, &["commit", "--quiet", "-m", "Start"]);
    let digest = |root: &Path| -> Value {
        let shown: Value = serde_json::from_str(&succeed(cli(root, &["show", "-p", "probe", "--trust", "--json"])).0).unwrap();
        shown["provenance"]["definitionDigest"].clone()
    };
    let before = digest(root);
    write(root, &format!("{folder}/messages/es.json"), r#"{"/title": "Sonda de prueba"}"#);
    assert_eq!(digest(root), before, "a translation changed the digest");
    // A file in the folder that isn't a catalog is a source like any other.
    write(root, &format!("{folder}/messages/data/table.json"), "{}");
    let with_data = digest(root);
    assert_ne!(with_data, before, "a source beside the catalogs no longer counts");
    let before = with_data;
    write(
        root,
        &format!("{folder}/extract.mjs"),
        "// changed\nprocess.stdout.write(JSON.stringify({protocolVersion: 0, schema: 'graph/v0', entities: [], relationships: []}))\n",
    );
    assert_ne!(digest(root), before, "the extractor's own source no longer counts");
}
