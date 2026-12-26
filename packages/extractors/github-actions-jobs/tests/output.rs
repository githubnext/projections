//! github-actions-jobs' output, pinned: the extraction (or failure) and the diagnostics it writes for each fixture and
//! input, byte for byte, so a change to how it is built can prove its output unchanged.

use projections_extractor_github_actions_jobs::collect;
use projections_extractor_sdk::{Diagnostic, Failed, Summaries, testing};
use serde_json::{Value, json};
use std::fs;
use std::path::{Path, PathBuf};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures")
}

/// A fresh directory under the workspace's target directory, canonical.
fn scratch(name: &str) -> PathBuf {
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/github-actions-jobs-output")
        .join(format!("{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    root.canonicalize().unwrap()
}

/// Compares `actual` with the file at `path`, byte for byte, or writes it there with `PROJECTIONS_UPDATE_GOLDEN=1`.
fn golden(path: &Path, actual: &str) {
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(path, actual).unwrap();
        return;
    }
    let expected =
        fs::read_to_string(path).unwrap_or_else(|error| panic!("{}: {error}; set PROJECTIONS_UPDATE_GOLDEN=1 to write it", path.display()));
    assert!(
        expected == actual,
        "{} differs from the output; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{actual}",
        path.display()
    );
}

/// Pins what collecting `root` with `inputs` writes: the extraction as `<name>.json` (or the failure as `<name>.txt`),
/// and its diagnostics as `<name>.diagnostics.txt` when it has any.
fn check(name: &str, root: &Path, inputs: Value) {
    let goldens = fixtures().join("goldens");
    fs::create_dir_all(&goldens).unwrap();
    let root = root.canonicalize().unwrap();
    let definition = json!({"id": "jobs", "extractor": "github-actions-jobs", "inputs": inputs});
    let cx = testing::context(&root, definition);
    match testing::extract(&cx, collect) {
        Ok(extraction) => golden(
            &goldens.join(format!("{name}.json")),
            &format!("{}\n", serde_json::to_string_pretty(&extraction).unwrap()),
        ),
        Err(error) => golden(&goldens.join(format!("{name}.txt")), &format!("{error:#}\n")),
    }
    let diagnostics = cx.diagnostics();
    let file = goldens.join(format!("{name}.diagnostics.txt"));
    if !diagnostics.is_empty() || file.exists() {
        golden(&file, &diagnostics);
    }
}

const WORKFLOW: &str = ".github/workflows/ci.yml";

/// Workflows the fixtures don't have: every way the declared graph fails, and job forms they don't use.
const CASES: [(&str, &str); 12] = [
    ("malformed", "on: push\njobs:\n  build: [\n"),
    (
        "duplicate-key",
        "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n  build:\n    runs-on: macos-latest\n",
    ),
    ("no-jobs", "on: push\njobs: {}\n"),
    ("jobs-not-a-mapping", "on: push\njobs: [build]\n"),
    ("job-not-a-mapping", "on: push\njobs:\n  build: ubuntu-latest\n"),
    (
        "needs-expression",
        "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n  test:\n    needs: ${{ inputs.first }}\n    runs-on: ubuntu-latest\n",
    ),
    (
        "needs-undeclared",
        "on: push\njobs:\n  test:\n    needs: [build]\n    runs-on: ubuntu-latest\n",
    ),
    (
        "needs-not-strings",
        "on: push\njobs:\n  build:\n    runs-on: ubuntu-latest\n  test:\n    needs: {build: true}\n    runs-on: ubuntu-latest\n",
    ),
    (
        "needs-cycle",
        "on: push\njobs:\n  build:\n    needs: test\n    runs-on: ubuntu-latest\n  test:\n    needs: [lint]\n    runs-on: ubuntu-latest\n  lint:\n    needs: build\n    runs-on: ubuntu-latest\n",
    ),
    (
        "no-trigger",
        "jobs:\n  build:\n    runs-on: ubuntu-latest\n  test:\n    needs: build\n    runs-on: ubuntu-latest\n",
    ),
    (
        "reusable",
        "name: Deploy\non:\n  workflow_dispatch:\n    inputs:\n      target: {type: string}\n  push:\n    branches: [main]\n    paths-ignore: ['docs/**']\njobs:\n  build:\n    name: Build ${{ github.sha }}\n    runs-on: {group: large-runners, labels: [linux, x64]}\n    timeout-minutes: 30\n    continue-on-error: true\n    container: {image: 'node:22'}\n    services:\n      db:\n        image: postgres:16\n        ports: ['5432:5432']\n        env: {POSTGRES_PASSWORD: secret}\n      cache: redis:7\n    steps:\n      - uses: actions/checkout@v4\n      - uses: actions/checkout@v4\n      - uses: ./.github/actions/setup\n      - run: npm ci\n  deploy:\n    needs: [build, build]\n    if: github.ref == 'refs/heads/main'\n    environment: {name: production, url: 'https://example.com'}\n    uses: example/workflows/.github/workflows/deploy.yml@v2\n    with: {environment: production}\n    secrets: inherit\n",
    ),
    (
        "matrix-forms",
        "on: [push]\njobs:\n  dynamic:\n    runs-on: ubuntu-latest\n    strategy:\n      matrix: ${{ fromJSON(needs.plan.outputs.matrix) }}\n  unresolved:\n    runs-on: ${{ matrix.os }}\n    strategy:\n      fail-fast: false\n      max-parallel: 2\n      matrix:\n        os: [ubuntu-latest]\n        include:\n          - os: ${{ inputs.os }}\n  wide:\n    runs-on: ubuntu-latest\n    strategy:\n      matrix:\n        a: [1, 2, 3, 4, 5, 6, 7]\n        b: [1, 2, 3, 4, 5, 6, 7]\n        c: [1, 2, 3, 4, 5, 6]\n",
    ),
];

#[test]
fn every_fixture_and_input_writes_its_golden_output() {
    let mut cases: Vec<String> = fs::read_dir(fixtures())
        .unwrap()
        .map(|entry| entry.unwrap())
        .filter(|entry| entry.path().join("inputs.json").is_file())
        .map(|entry| entry.file_name().to_string_lossy().into_owned())
        .collect();
    cases.sort();
    for case in &cases {
        let directory = fixtures().join(case);
        let inputs: Value = serde_json::from_str(&fs::read_to_string(directory.join("inputs.json")).unwrap()).unwrap();
        for side in ["before", "after"] {
            if directory.join(side).is_dir() {
                check(&format!("{case}-{side}"), &directory.join(side), inputs.clone());
            }
        }
    }
    check("workflow", &fixtures(), json!({"workflowPath": "workflow.yml"}));
    check("absent", &fixtures(), json!({"workflowPath": ".github/workflows/missing.yml"}));
    check("no-input", &fixtures(), json!({}));

    for (name, yaml) in CASES {
        let root = scratch(name);
        let path = root.join(WORKFLOW);
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, yaml).unwrap();
        check(name, &root, json!({"workflowPath": WORKFLOW}));
        fs::remove_dir_all(&root).unwrap();
    }
}

#[test]
fn a_failure_is_summarized_in_the_built_ins_own_words() {
    let root = scratch("summary");
    let path = root.join(WORKFLOW);
    fs::create_dir_all(path.parent().unwrap()).unwrap();
    fs::write(&path, "on: push\njobs:\n  test:\n    needs: [build]\n    runs-on: ubuntu-latest\n").unwrap();
    let definition = json!({"id": "jobs", "extractor": "github-actions-jobs", "inputs": {"workflowPath": WORKFLOW}});
    let error = testing::extract(&testing::context(&root, definition), collect).unwrap_err();
    fs::remove_dir_all(&root).unwrap();
    // What the job names stays in the first error, which the shared summary doesn't repeat.
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(failed.summary, "A job needs a job the workflow doesn't declare: fix its needs");
    assert_eq!(
        failed.first,
        Some(Diagnostic::new("jobs.test.needs names build, which the workflow does not declare").at(WORKFLOW, None))
    );
}
