//! Contexts and golden-file helpers for extractor tests.
//!
//! Enabled by the `testing` feature, which only extractor dev-dependencies use.

mod preservation;

pub use preservation::{Composition, compose, compose_with};

use crate::{Context, Output};
use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::Arc;

/// The runner's launch variables for a test that starts a real tool. Node needs
/// `SystemRoot` to initialize on Windows. Look up each name directly because the
/// environment can list it with different casing.
pub fn tool_environment() -> BTreeMap<String, String> {
    ["PATH", "SystemRoot"]
        .into_iter()
        .filter_map(|name| Some((name.to_owned(), std::env::var(name).ok()?)))
        .collect()
}

/// The variable naming the toolchains whose absence fails a test that needs one rather than skipping it,
/// comma-separated (`python,php,node`), as the CI jobs that install them set it.
pub const REQUIRE_TOOLCHAINS: &str = "PROJECTIONS_REQUIRE_TOOLCHAINS";

/// Whether [`REQUIRE_TOOLCHAINS`] names `toolchain`: a test that needs it then panics, saying why, when it is missing or
/// too old, rather than skip and pass.
pub fn toolchain_required(toolchain: &str) -> bool {
    std::env::var(REQUIRE_TOOLCHAINS)
        .unwrap_or_default()
        .split(',')
        .any(|name| name.trim() == toolchain)
}

/// Skips a test that needs `toolchain`, saying `why` on stderr, or, when [`toolchain_required`] says it must run,
/// panics with `why`.
///
/// # Panics
///
/// When [`REQUIRE_TOOLCHAINS`] names `toolchain`.
pub fn skip_without(toolchain: &str, why: &str) {
    assert!(!toolchain_required(toolchain), "{REQUIRE_TOOLCHAINS} names {toolchain}, but {why}");
    eprintln!("skipped: {why}");
}

/// The request a runner sends for `definition` examining `root`, with `root` as
/// the working checkout.
pub fn request(root: &Path, definition: Value, trusted: bool) -> Value {
    json!({
        "protocolVersion": 0,
        "projection": {"id": definition["id"].as_str().unwrap_or("test"), "definition": definition},
        "repository": {
            "root": root,
            "checkout": root,
            "revision": {"kind": "working-tree", "ref": "working-tree", "commit": "0000000000000000000000000000000000000000", "dirty": false}
        },
        "capabilities": {"trusted": trusted, "network": false}
    })
}

/// The request a runner sends for `definition` reading `checkout`'s files as a commit from Git objects
/// (`repository.mode` `git-objects`), with no directory on disk: a new Git repository in `checkout` with its files
/// staged, read from their tree. It runs the `git` on this process's `PATH`.
///
/// # Panics
///
/// When Git doesn't run or fails.
pub fn git_objects(checkout: &Path, definition: Value, trusted: bool) -> Value {
    let git = |args: &[&str]| {
        let output = crate::launch::launch("git", Some("Preparing a test's Git objects"))
            .args(args)
            .current_dir(checkout)
            .output()
            .expect("git runs");
        assert!(output.status.success(), "git {args:?}: {output:?}");
        String::from_utf8_lossy(&output.stdout).trim().to_owned()
    };
    git(&["init", "-q"]);
    git(&["add", "-A"]);
    let tree = git(&["write-tree"]);
    json!({
        "protocolVersion": 0,
        "projection": {"id": definition["id"].as_str().unwrap_or("test"), "definition": definition},
        "repository": {
            "mode": "git-objects",
            "git": {"directory": checkout.join(".git"), "tree": tree},
            "revision": {"kind": "commit", "ref": "HEAD", "commit": tree, "dirty": false}
        },
        "capabilities": {"trusted": trusted, "network": false}
    })
}

/// An untrusted context for the extractor named by `definition` examining
/// `root`, with an empty environment and no tools: running one fails as a
/// missing tool does.
pub fn context(root: &Path, definition: Value) -> Context {
    with_trust(root, definition, false)
}

/// [`context`], trusted.
pub fn trusted(root: &Path, definition: Value) -> Context {
    with_trust(root, definition, true)
}

fn with_trust(root: &Path, definition: Value, trusted: bool) -> Context {
    let extractor = definition["extractor"].as_str().unwrap_or("test").to_owned();
    Context::new(&extractor, request(root, definition, trusted))
        .unwrap()
        .with_environment(Default::default())
        .with_tools(|invocation| {
            let missing = std::io::Error::new(std::io::ErrorKind::NotFound, "No such file");
            Err(anyhow::Error::new(missing).context(format!("Could not start {}", invocation.argv[0])))
        })
}

/// Runs `call` as a child process, its program as its argv names it, bounded as it says, through [`crate::launch`]: for a
/// test context's [`Context::with_tools`] that runs real tools, as `spawn_bounded` did.
///
/// # Errors
///
/// As a tool [`Context::tool`] runs fails.
pub fn run_tool(call: &crate::Invocation<'_>) -> anyhow::Result<Output> {
    crate::process::bounded(call.argv, call.cwd, call.stdin, call.environment, call.max_stdout, call.purpose)
}

/// A stand-in for a tool: argv and working directory in, output out.
pub type Runner = dyn Fn(&[String], &Path) -> anyhow::Result<Output> + Send + Sync;

/// What a runner gives an extractor process, for tests: trust, the working
/// checkout and how tools run (by default they are missing). The environment is
/// empty.
pub struct Process {
    pub trusted: bool,
    pub checkout: PathBuf,
    pub runner: Option<Arc<Runner>>,
}

impl Process {
    /// An untrusted process whose working checkout is `checkout`.
    pub fn new(checkout: &Path) -> Self {
        Self {
            trusted: false,
            checkout: checkout.to_path_buf(),
            runner: None,
        }
    }

    /// The context for `definition` examining `root`.
    pub fn context(&self, root: &Path, definition: Value) -> Context {
        let extractor = definition["extractor"].as_str().unwrap_or("test").to_owned();
        let mut request = request(root, definition, self.trusted);
        request["repository"]["checkout"] = json!(self.checkout);
        let runner = self.runner.clone();
        Context::new(&extractor, request)
            .unwrap()
            .with_environment(Default::default())
            .with_tools(move |call| match &runner {
                Some(runner) => runner(call.argv, call.cwd),
                None => {
                    let missing = std::io::Error::new(std::io::ErrorKind::NotFound, "No such file");
                    Err(anyhow::Error::new(missing).context(format!("Could not start {}", call.argv[0])))
                }
            })
    }
}

/// What `collect` returns for `cx` as a runner receives it, with the missing
/// inputs and `presence` [`Context::finish`] adds, as [`crate::serve`] does.
pub fn extract(cx: &Context, collect: impl FnOnce(&Context) -> anyhow::Result<Value>) -> anyhow::Result<Value> {
    collect(cx).and_then(|extraction| cx.finish(extraction))
}

/// Compares `actual` with the JSON golden file, rewriting it when
/// `PROJECTIONS_UPDATE_GOLDEN=1`. An extraction must report its `presence`, as
/// every built-in does on every path.
pub fn golden(path: &Path, actual: &Value) {
    if actual.get("protocolVersion").is_some() {
        assert!(
            matches!(actual["presence"].as_str(), Some("present" | "absent")),
            "{} doesn't report presence; built-ins write it on every path (see testing::extract)",
            path.display()
        );
    }
    let rendered = format!("{}\n", serde_json::to_string_pretty(actual).unwrap());
    if std::env::var("PROJECTIONS_UPDATE_GOLDEN").as_deref() == Ok("1") {
        fs::write(path, &rendered).unwrap();
        return;
    }
    let expected = fs::read_to_string(path).unwrap_or_else(|error| {
        panic!(
            "Cannot read golden file {} ({error}); set PROJECTIONS_UPDATE_GOLDEN=1 to create it",
            path.display()
        )
    });
    let expected: Value = serde_json::from_str(&expected).unwrap();
    assert!(
        &expected == actual,
        "{} differs from the extraction; set PROJECTIONS_UPDATE_GOLDEN=1 to accept:\n{rendered}",
        path.display()
    );
}
