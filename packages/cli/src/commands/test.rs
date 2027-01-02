//! `test`: runs projections' test files and everything that runs code, by kind (decision 0225).

use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Result, bail};
use clap::{Args, ValueEnum};

use super::{Execution, install_cancellation, output, reported};
use crate::{browser, check, help_text};

/// A kind of test `projections test` runs.
#[derive(Clone, Copy, PartialEq, Eq, ValueEnum)]
pub enum TestKind {
    /// Each custom comparator's comparator.test.yaml cases
    Comparators,
    /// Each rules.test.yaml's cases, and every rule's witnesses
    Rules,
    /// The working tree's extraction, its audits, the rules over it and the comparison with HEAD
    Extractors,
    /// A custom renderer's build and the renderer checks in a headless browser
    Renderers,
}

impl TestKind {
    fn kind(self) -> check::Kind {
        match self {
            Self::Comparators => check::Kind::Comparators,
            Self::Rules => check::Kind::Rules,
            Self::Extractors => check::Kind::Extractors,
            Self::Renderers => check::Kind::Renderers,
        }
    }
}

#[derive(Args)]
#[command(
    long_about = help_text::from_markdown(include_str!("help/test.long-about.md")),
    after_help = help_text::from_markdown(include_str!("help/test.after-help.md"))
)]
pub struct Test {
    /// The kinds of test to run: comparators, rules, extractors or renderers [default: every kind]
    #[arg(value_enum, value_name = "KIND")]
    pub kinds: Vec<TestKind>,
    /// The projections to test [default: every one the working tree defines]
    #[arg(short = 'p', long = "projection", value_name = "ID")]
    pub projections: Vec<String>,
    /// Write or rewrite the snapshots of comparator tests (never their expectations); only with the comparators kind named
    #[arg(long)]
    pub update: bool,
    /// Also report comparator tests' rule coverage: which of the comparator file's functions, expressions and branches the cases run, and where the rest are
    #[arg(long)]
    pub coverage: bool,
    /// Fail, rather than warn, when a rerun of the working tree gives a different extraction (CI uses it for built-in extractors)
    #[arg(long)]
    pub strict_determinism: bool,
    /// Also extract this commit here and compare it with CI's artifact for it (with --remote or --artifact), to find environment drift
    #[arg(long, value_name = "REVISION")]
    pub parity: Option<String>,
    /// Run the renderer checks on this saved extraction (a projections.extraction document, as show --output writes it) or extractor output for the one projection, instead of extracting the working tree; only with the renderers kind named. A file that is neither, or another projection's, is an input error (exit status 2)
    #[arg(long, value_name = "FILE", conflicts_with = "no_browser")]
    pub from: Option<PathBuf>,
    /// Skip the renderer checks, which need Chrome, Chromium or Edge; a custom renderer is still built
    #[arg(long)]
    pub no_browser: bool,
    /// Run the renderer checks on this scenario only, for the one projection: `working-tree`, `head` (HEAD → working
    /// tree) or a scenario of its renderer package's scenarios.json. Naming only scenarios.json ones skips extracting
    /// and comparing. Repeat it for several [default: every scenario]
    #[arg(long = "scenario", value_name = "ID", conflicts_with_all = ["no_browser", "from"])]
    pub scenarios: Vec<String>,
    /// Run only this renderer check, by ID (`opens-fitted`, `neutral-endpoints`, …). Repeat it for several [default:
    /// every check]
    #[arg(long = "only", value_name = "CHECK", conflicts_with = "no_browser")]
    pub only: Vec<String>,
    /// Chrome, Chromium or Edge executable. Default: PROJECTIONS_BROWSER, else found on PATH or in its usual install location
    #[arg(long, value_name = "PATH")]
    pub browser: Option<PathBuf>,
    /// Run the browser without its sandbox, which Chrome needs to start as root (in a container, say). Custom renderers
    /// from the repository then run without the browser's process isolation. Default: off, unless
    /// PROJECTIONS_BROWSER_NO_SANDBOX is 1
    #[arg(long)]
    pub browser_no_sandbox: bool,
    /// Seconds the renderer checks may take on each scenario. Default: for each check the scenario runs, 3 seconds and 3
    /// times its first render, at least 120 and at most 900. When it runs out, the checks that finished keep their results
    /// and the running one fails
    #[arg(long, value_name = "SECONDS")]
    pub timeout: Option<u64>,
    /// Print the projections.test document
    #[arg(long)]
    pub json: bool,
    #[command(flatten)]
    pub execution: Execution,
}

impl Test {
    /// The kinds it runs: those named, or every one.
    fn runs(&self, kind: TestKind) -> bool {
        self.kinds.is_empty() || self.kinds.contains(&kind)
    }

    /// Each flag given whose kind the run leaves out, with that kind: a flag only one kind reads would otherwise do
    /// nothing, unnoticed.
    fn stray_flags(&self) -> Vec<(&'static str, TestKind)> {
        let given = [
            ("--coverage", self.coverage, TestKind::Comparators),
            ("--strict-determinism", self.strict_determinism, TestKind::Extractors),
            ("--parity", self.parity.is_some(), TestKind::Extractors),
            ("--no-browser", self.no_browser, TestKind::Renderers),
            ("--scenario", !self.scenarios.is_empty(), TestKind::Renderers),
            ("--only", !self.only.is_empty(), TestKind::Renderers),
            ("--browser", self.browser.is_some(), TestKind::Renderers),
            ("--browser-no-sandbox", self.browser_no_sandbox, TestKind::Renderers),
            ("--timeout", self.timeout.is_some(), TestKind::Renderers),
        ];
        given
            .into_iter()
            .filter(|(_, given, kind)| *given && !self.runs(*kind))
            .map(|(flag, _, kind)| (flag, kind))
            .collect()
    }

    /// Why its flags can't run together, if they can't.
    fn conflict(&self) -> Option<String> {
        let named = |kind: TestKind| self.kinds.contains(&kind);
        if self.update && !named(TestKind::Comparators) {
            return Some(
                "--update writes comparator tests' snapshots, so name the comparators kind: projections test comparators --update".into(),
            );
        }
        if self.from.is_some() && !named(TestKind::Renderers) {
            return Some(
                "--from runs the renderer checks on a saved extraction, so name the renderers kind: projections test renderers -p ID --from FILE"
                    .into(),
            );
        }
        if self.from.is_some() && named(TestKind::Extractors) {
            return Some("--from supplies the extraction, so nothing is extracted: leave out the extractors kind".into());
        }
        self.stray_flags().first().map(|(flag, kind)| {
            format!(
                "{flag} belongs to the {kind} tests, which this run leaves out: name {kind} too",
                kind = kind.kind().name()
            )
        })
    }
}

/// `test`: runs every test file and everything that runs code, of the kinds named.
pub async fn test(directory: &Path, mut args: Test) -> Result<()> {
    if let Some(conflict) = args.conflict() {
        bail!(conflict);
    }
    let ci = crate::runtime::in_ci();
    // A CI job tests the commit it checked out in place, with what it built, as the Action's --in-place does.
    args.execution.sources.in_place |= ci;
    let runner = args.execution.runner(directory)?;
    install_cancellation(&runner)?;
    let render = args.runs(TestKind::Renderers) && !args.no_browser;
    let report = check::check(
        &runner,
        check::Options {
            ids: args.projections,
            render,
            scenarios: args.scenarios,
            only: args.only,
            browser: args.browser,
            sandbox: browser::Sandbox::chosen(args.browser_no_sandbox),
            png: None,
            from: args.from,
            timeout: args.timeout.map(Duration::from_secs),
            cancel: runner.cancel.clone(),
            update: args.update,
            coverage: args.coverage,
            parity: args.parity,
            strict_determinism: args.strict_determinism,
            mode: check::Mode::Test(check::Test {
                kinds: args.kinds.iter().map(|kind| kind.kind()).collect(),
                ci,
            }),
            execution: Vec::new(),
        },
    )
    .await?;
    if args.json {
        output(&report, None, 32 * 1024 * 1024)?;
    } else {
        io::stdout().lock().write_all(check::text(&report).as_bytes())?;
    }
    reported(report["ok"] == true, String::new)?;
    Ok(())
}
