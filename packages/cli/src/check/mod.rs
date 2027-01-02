//! `projections check` and `projections test`: verify a projection end to end, the way an agent must before claiming
//! it works. For each selected projection: its definition is valid, the working tree extracts, `HEAD` compares with it
//! (applying the working tree's definition to both), its custom comparator passes the tests beside its comparator
//! file, a custom renderer's bundle is built and current, and the renderer passes the checks every renderer is held to,
//! in the real host frame of a headless browser. `projections test` runs the steps of the kinds it names
//! ([`Kind`]); `projections check` still runs them all (decision 0225 moves them to `test`).

mod budget;
mod churn;
mod constants;
mod projection;
mod render;
pub(crate) use render::shell_word;
mod renderer;
mod renderer_package;
mod reproducibility;
mod rules;
mod scenarios;
mod stage;
mod text;
mod validate;

pub use text::text;

use crate::{browser, diagnostics, runtime::Runner};
use anyhow::{Context, Result, ensure};
use projection::Checker;
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    time::Duration,
};

pub struct Options {
    /// The projections to check; empty for every one the working tree defines.
    pub ids: Vec<String>,
    /// Run the renderer checks in a headless browser.
    pub render: bool,
    /// The scenarios to run the renderer checks on, by ID; empty for every one.
    pub scenarios: Vec<String>,
    /// The renderer checks to run, by ID; empty for every one.
    pub only: Vec<String>,
    /// The browser executable, when not found automatically.
    pub browser: Option<PathBuf>,
    /// Whether the browser runs with its sandbox.
    pub sandbox: browser::Sandbox,
    /// Write a PNG of the (single) projection's working tree here.
    pub png: Option<PathBuf>,
    /// Check this extractor output (what the extractor writes to stdout) for
    /// the single projection, instead of extracting the working tree.
    pub from: Option<PathBuf>,
    /// The time the renderer checks may take on each scenario, and `--png` to paint; `None` for each one's default
    /// ([`budget::Budget`], [`crate::snapshot::paint_timeout`]): the checks by their first render's time, the picture by
    /// the document's size.
    pub timeout: Option<Duration>,
    pub cancel: Arc<AtomicBool>,
    /// Write or rewrite comparator tests' snapshots.
    pub update: bool,
    /// Measure comparator tests' rule coverage.
    pub coverage: bool,
    /// Compare a local extraction of this commit with CI's artifact for it.
    pub parity: Option<String>,
    /// Fail, rather than warn, when a rerun of the working tree differs.
    pub strict_determinism: bool,
    /// Which command runs: `check`, or `test` of some kinds.
    pub mode: Mode,
    /// The execution options the command was given, as words (`--artifact DIR`, `--remote=on`, …), which the command a
    /// moving step names keeps, so following it examines what this run did.
    pub execution: Vec<String>,
}

/// The command a run is: `projections check`, which runs every step, or only validates (`--static`), or
/// `projections test`, which runs the steps of the kinds it names.
#[derive(Clone, Debug, Default)]
pub enum Mode {
    /// A bare `projections check`: every step, each one moving to `projections test` saying so. A later release makes it
    /// fail, asking for `--static` or `--all` (deprecations: check-runs-tests).
    #[default]
    Check,
    /// `projections check --all`: every step, as a bare `check` runs them (deprecations: check-all).
    All,
    /// `projections check --static`: validation only, running no test case, extractor, build or browser.
    Static,
    Test(Test),
}

/// What `projections test` runs.
#[derive(Clone, Debug, Default)]
pub struct Test {
    /// The kinds to run; empty for every one.
    pub kinds: Vec<Kind>,
    /// It runs in CI, where it examines only the commit checked out and fixtures (decision 0203): a revision-backed
    /// case, or `--parity`, of another commit is skipped.
    pub ci: bool,
}

/// A kind of test `projections test` runs.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Kind {
    /// Each `comparator.test.yaml`'s cases.
    Comparators,
    /// Each `rules.test.yaml`'s cases, and that every rule fires and has a conforming witness.
    Rules,
    /// The working tree's extraction and its audits, the rules over it, the comparison with `HEAD` and `--parity`.
    Extractors,
    /// A custom renderer's build, then the renderer checks in a headless browser.
    Renderers,
}

impl Kind {
    pub const ALL: [Kind; 4] = [Kind::Comparators, Kind::Rules, Kind::Extractors, Kind::Renderers];

    /// Its name on the command line and in a `projections.test` document.
    pub fn name(self) -> &'static str {
        match self {
            Kind::Comparators => "comparators",
            Kind::Rules => "rules",
            Kind::Extractors => "extractors",
            Kind::Renderers => "renderers",
        }
    }
}

impl Options {
    /// Whether the run includes `kind`'s steps: `check` runs every kind, and `test` the ones it names (every one when it
    /// names none).
    fn runs(&self, kind: Kind) -> bool {
        match &self.mode {
            Mode::Check | Mode::All => true,
            Mode::Static => false,
            Mode::Test(test) => test.kinds.is_empty() || test.kinds.contains(&kind),
        }
    }

    /// The command, as a rerun of part of this run starts.
    fn command(&self) -> &'static str {
        match self.mode {
            Mode::Check | Mode::Static => "projections check",
            Mode::All => "projections check --all",
            Mode::Test(_) => "projections test renderers",
        }
    }

    /// The flag that runs without a browser.
    fn no_browser(&self) -> &'static str {
        match self.mode {
            Mode::Check | Mode::All | Mode::Static => "--no-render",
            Mode::Test(_) => "--no-browser",
        }
    }

    /// Whether it's `projections check` running the steps that move to `projections test` (decision 0225), so each says
    /// so.
    fn moving(&self) -> bool {
        matches!(self.mode, Mode::Check | Mode::All)
    }

    /// In CI under `projections test`: only the commit checked out is examined.
    fn ci(&self) -> bool {
        matches!(&self.mode, Mode::Test(Test { ci: true, .. }))
    }

    /// Whether only renderer scenarios are checked, none of them the working tree's or HEAD's, so nothing is
    /// extracted.
    fn renderer_only(&self) -> bool {
        !self.scenarios.is_empty() && !self.scenarios.iter().any(|id| id == "working-tree" || id == "head")
    }
}

/// Why CI skips examining `revision` under `projections test`: a CI job examines only the commit it checked out
/// (decision 0203), so a revision that resolves to another commit, or to none, isn't run there. `None` to run it: outside
/// CI (no `checked_out`), for the working tree, and for a revision that resolves to the commit checked out.
pub(crate) fn skipped_in_ci(runner: &Runner, root: &Path, checked_out: Option<&str>, revision: &str) -> Option<String> {
    let commit = checked_out?;
    if revision == "working-tree" {
        return None;
    }
    let short = |commit: &str| commit.chars().take(constants::SHORT_COMMIT).collect::<String>();
    match runner.resolve(root, revision) {
        Ok(resolved) if resolved == commit => None,
        Ok(resolved) => Some(format!(
            "In CI, projections test examines only the commit checked out ({}), and {revision} is {} (decision 0203); the job that checks that commit out tests it",
            short(commit),
            short(&resolved)
        )),
        Err(_) => Some(format!(
            "In CI, projections test examines only the commit checked out ({}), and {revision} doesn't resolve here (decision 0203)",
            short(commit)
        )),
    }
}

/// In CI, why an extraction of the commit checked out didn't run in place, with what the job built: a container's
/// read-only copy, or a copy made because the checkout's tracked files differ from the commit. `None` when it ran in
/// place, or read Git's objects, which hold the same commit.
pub(crate) fn not_in_place(document: &Value) -> Option<String> {
    let provenance = &document["provenance"];
    if !provenance["toolchain"]["containerImage"].is_null() {
        return Some("Container isolation (--container-image) ran it on a read-only copy, not in place with what this job built".into());
    }
    let source = provenance["execution"]["source"].as_str()?;
    matches!(source, "local-workspace" | "local-materialized").then(|| {
        format!("It ran on a copy ({source}), not in place with what this job built: the checkout's tracked files differ from the commit")
    })
}

/// Why a repository without definitions has nothing to check.
const NOTHING_DEFINED: &str = "This repository defines no projections yet. Create one with projections init <id>";

/// One check's outcome: `pass`, `fail`, `warn` or `skip`.
fn step(id: &str, title: &str, status: &str, message: impl Into<String>) -> Value {
    json!({"id": id, "title": title, "status": status, "message": message.into()})
}

fn failed(id: &str, title: &str, error: &anyhow::Error) -> Value {
    let report = diagnostics::report(error);
    let mut value = step(id, title, "fail", report["message"].as_str().unwrap_or_default());
    value["error"] = report;
    value
}

/// The check report for `options`, as a `projections.check` document.
pub async fn check(runner: &Runner, options: Options) -> Result<Value> {
    let root = runner.repository_root()?;
    // An invalid definition file fails its own projection's check; the others are checked.
    let authored = crate::workspace::authored(&root);
    // Comparator test files no projection uses run without a definition, so test runs them in a repository with none,
    // even one without commits.
    let suites_alone = matches!(options.mode, Mode::Test(_)) && options.runs(Kind::Comparators) && options.ids.is_empty();
    ensure!(authored || suites_alone, NOTHING_DEFINED);
    let (definitions, invalid) = if authored {
        runner
            .discover_all("working-tree")
            .context("The working tree's projection definitions can't be read")?
    } else {
        (Vec::new(), Vec::new())
    };
    let mut broken: Vec<&Value> = invalid
        .iter()
        .filter(|failure| options.ids.is_empty() || options.ids.iter().any(|id| failure["id"] == id.as_str()))
        .collect();
    broken.dedup_by(|a, b| a["path"] == b["path"]);
    let selected = select(definitions, &invalid, &options.ids)?;
    ensure!(
        options.png.is_none() || selected.len() + broken.len() == 1,
        "--png writes one projection's image: select it with -p"
    );
    ensure!(
        options.from.is_none() || selected.len() + broken.len() == 1,
        "--from checks one projection's extraction: select it with -p"
    );
    ensure!(
        options.scenarios.is_empty() || selected.len() + broken.len() == 1,
        "--scenario names one projection's scenarios: select it with -p"
    );
    let head = runner.resolve(&root, "HEAD").ok();
    let checker = Checker {
        runner,
        has_head: head.is_some(),
        checked_out: options.ci().then_some(head).flatten(),
        executable: options.render.then(|| browser::find(options.browser.as_deref())),
        root,
        options: &options,
        browsers: browser::Pool::new(),
    };
    let mut projections: Vec<Value> = broken.iter().map(|failure| invalid_entry(failure)).collect();
    let mut checked = Ok(());
    for definition in &selected {
        match checker.projection(definition).await {
            Ok(projection) => projections.push(projection),
            Err(error) => {
                checked = Err(error);
                break;
            }
        }
    }
    let browsers = checker.browsers.clone();
    tokio::task::spawn_blocking(move || browsers.close()).await?;
    checked?;
    let ok = projections.iter().all(|projection| projection["ok"] == true);
    Ok(match &options.mode {
        Mode::Check | Mode::All | Mode::Static => {
            json!({"format": "projections.check", "version": 0, "ok": ok, "projections": projections})
        }
        Mode::Test(test) => {
            let kinds: Vec<&str> = Kind::ALL
                .into_iter()
                .filter(|kind| test.kinds.is_empty() || test.kinds.contains(kind))
                .map(Kind::name)
                .collect();
            let mut report = json!({"format": "projections.test", "version": 0, "ok": ok, "kinds": kinds, "projections": projections});
            // Every comparator test file runs: those no projection uses too, when no projection is named.
            if options.runs(Kind::Comparators) && options.ids.is_empty() {
                let suites: Vec<Value> = crate::comparator_tests::standalone(runner, options.update, options.coverage)?
                    .iter()
                    .map(|suite| {
                        let mut step = crate::comparator_tests::step(suite);
                        step["title"] = json!(suite.path);
                        step
                    })
                    .collect();
                ensure!(authored || !suites.is_empty(), NOTHING_DEFINED);
                if !suites.is_empty() {
                    report["ok"] = json!(ok && suites.iter().all(|step| step["status"] != "fail"));
                    report["suites"] = json!(suites);
                }
            }
            report
        }
    })
}

/// The definitions `ids` selects (all when empty), leaving out invalid ones.
fn select(definitions: Vec<Value>, invalid: &[Value], ids: &[String]) -> Result<Vec<Value>> {
    if ids.is_empty() {
        return Ok(definitions);
    }
    ids.iter()
        .filter(|id| !invalid.iter().any(|failure| failure["id"] == id.as_str()))
        .map(|id| {
            definitions
                .iter()
                .find(|definition| definition["id"] == id.as_str())
                .cloned()
                .with_context(|| {
                    format!(
                        "The working tree defines no projection {id}; it defines {}",
                        definitions
                            .iter()
                            .filter_map(|definition| definition["id"].as_str())
                            .collect::<Vec<_>>()
                            .join(", ")
                    )
                })
        })
        .collect()
}

/// An invalid definition file's report entry: its definition step fails.
fn invalid_entry(failure: &Value) -> Value {
    let id = failure["id"].as_str().unwrap_or_default();
    let definition = step("definition", "Definition", "fail", crate::runtime::invalid_summary(failure));
    json!({
        "id": id, "title": id, "path": failure["path"], "ok": false, "steps": [definition],
        "diagnostics": failure["diagnostics"],
    })
}

#[cfg(test)]
mod tests;
