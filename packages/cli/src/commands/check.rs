//! `check`: verifies projections end to end, or with `--static`, only validates them (decision 0225).

use std::{
    io::{self, Write},
    path::{Path, PathBuf},
    time::Duration,
};

use anyhow::{Result, bail};
use clap::Args;

use super::{Execution, install_cancellation, output, reported};
use crate::{browser, check, help_text};

#[derive(Args)]
#[command(
    long_about = help_text::from_markdown(include_str!("help/check.long-about.md")),
    after_help = help_text::from_markdown(include_str!("help/check.after-help.md"))
)]
pub struct Check {
    /// The projections to check [default: every one the working tree defines]
    #[arg(short = 'p', long = "projection", value_name = "ID")]
    pub projections: Vec<String>,
    /// Only validate, running no test case, extractor, build or browser: definitions, that rules and comparator files
    /// load, renderer bundles, and with --from, a supplied extraction and its rules. projections test runs the rest
    #[arg(long = "static", conflicts_with = "all")]
    pub validate_only: bool,
    /// Run every step, the test cases, extractions, builds and renderer checks that move to projections test included, as
    /// a bare check does until a later release narrows it to --static (deprecations: check-all)
    #[arg(long)]
    pub all: bool,
    /// Also write a PNG of the (one) projection's working tree, drawn by its renderer
    #[arg(long, value_name = "FILE")]
    pub png: Option<PathBuf>,
    /// Check this saved extraction (a projections.extraction document, as show --output writes it) or extractor output (what the extractor writes to stdout) for the one projection instead of extracting the working tree; nothing runs, so hand-made extractions can be drawn and checked. A file that is neither, or another projection's, is an input error (exit status 2)
    #[arg(long, value_name = "FILE")]
    pub from: Option<PathBuf>,
    /// Skip the renderer checks, which need Chrome, Chromium or Edge
    #[arg(long, conflicts_with = "png")]
    pub no_render: bool,
    /// Run the renderer checks on this scenario only, for the one projection: `working-tree`, `head` (HEAD → working
    /// tree) or a scenario of its renderer package's scenarios.json. Naming only scenarios.json ones skips extracting
    /// and comparing, for a fast loop on renderer changes. Repeat it for several [default: every scenario]
    #[arg(long = "scenario", value_name = "ID", conflicts_with_all = ["no_render", "png", "from"])]
    pub scenarios: Vec<String>,
    /// Run only this renderer check, by ID (`opens-fitted`, `neutral-endpoints`, …). Repeat it for several [default:
    /// every check]
    #[arg(long = "only", value_name = "CHECK", conflicts_with = "no_render")]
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
    /// Write or rewrite the snapshots of comparator tests (never their expectations)
    #[arg(long)]
    pub update: bool,
    /// Also report comparator tests' rule coverage: which of the comparator file's functions, expressions and branches the cases run, and where the rest are
    #[arg(long)]
    pub coverage: bool,
    /// Also extract this commit here and compare it with CI's artifact for it (with --remote or --artifact), to find environment drift
    #[arg(long, value_name = "REVISION")]
    pub parity: Option<String>,
    /// Fail, rather than warn, when a rerun of the working tree gives a different extraction (CI uses it for built-in extractors)
    #[arg(long)]
    pub strict_determinism: bool,
    /// Print the projections.check document
    #[arg(long)]
    pub json: bool,
    #[command(flatten)]
    pub execution: Execution,
}

impl Check {
    /// The flags `check --static` doesn't take, which run tests, code or a browser, with the `projections test` command
    /// that takes each.
    fn test_flags(&self) -> Vec<(&'static str, &'static str)> {
        [
            ("--png", self.png.is_some(), "projections show --png FILE"),
            ("--no-render", self.no_render, "projections test --no-browser"),
            ("--scenario", !self.scenarios.is_empty(), "projections test renderers --scenario ID"),
            ("--only", !self.only.is_empty(), "projections test renderers --only CHECK"),
            ("--browser", self.browser.is_some(), "projections test renderers --browser PATH"),
            (
                "--browser-no-sandbox",
                self.browser_no_sandbox,
                "projections test renderers --browser-no-sandbox",
            ),
            ("--timeout", self.timeout.is_some(), "projections test renderers --timeout SECONDS"),
            ("--update", self.update, "projections test comparators --update"),
            ("--coverage", self.coverage, "projections test comparators --coverage"),
            ("--parity", self.parity.is_some(), "projections test extractors --parity REVISION"),
            (
                "--strict-determinism",
                self.strict_determinism,
                "projections test extractors --strict-determinism",
            ),
            (
                "--container-image",
                self.execution.container_image.is_some(),
                "projections test --container-image IMAGE",
            ),
        ]
        .into_iter()
        .filter(|(_, given, _)| *given)
        .map(|(flag, _, command)| (flag, command))
        .collect()
    }

    fn mode(&self) -> check::Mode {
        if self.validate_only {
            check::Mode::Static
        } else if self.all {
            check::Mode::All
        } else {
            check::Mode::Check
        }
    }
}

/// `check`: verifies projections end to end, or with `--static`, only validates them.
pub async fn check(directory: &Path, args: Check) -> Result<()> {
    if args.validate_only
        && let Some((flag, command)) = args.test_flags().first()
    {
        bail!("{flag} runs tests, code or a browser, which projections check --static doesn't: {command} takes it");
    }
    let mode = args.mode();
    let execution = execution_words(&args.execution);
    let runner = args.execution.runner(directory)?;
    install_cancellation(&runner)?;
    let report = check::check(
        &runner,
        check::Options {
            ids: args.projections,
            render: !args.no_render && !args.validate_only,
            scenarios: args.scenarios,
            only: args.only,
            browser: args.browser,
            sandbox: browser::Sandbox::chosen(args.browser_no_sandbox),
            png: args.png,
            from: args.from,
            timeout: args.timeout.map(Duration::from_secs),
            cancel: runner.cancel.clone(),
            update: args.update,
            coverage: args.coverage,
            parity: args.parity,
            strict_determinism: args.strict_determinism,
            mode,
            execution,
        },
    )
    .await?;
    if args.json {
        output(&report, None, 32 * 1024 * 1024)?;
    } else {
        io::stdout().lock().write_all(check::text(&report).as_bytes())?;
    }
    // The report ends by saying so.
    reported(report["ok"] == true, String::new)?;
    Ok(())
}

/// The execution options given, as the words that give them again: what the `projections test` command a moving step
/// names keeps (`--trust`, ignored, isn't one).
fn execution_words(execution: &Execution) -> Vec<String> {
    let name = |value: Option<clap::builder::PossibleValue>| value.map(|value| value.get_name().to_owned()).unwrap_or_default();
    let sources = &execution.sources;
    let mut words = Vec::new();
    if let Some(image) = &execution.container_image {
        words.extend(["--container-image".to_owned(), image.clone()]);
    }
    if let Some(engine) = execution.container_engine {
        words.extend(["--container-engine".to_owned(), name(clap::ValueEnum::to_possible_value(&engine))]);
    }
    if sources.no_cache {
        words.push("--no-cache".to_owned());
    }
    if let Some(remote) = sources.remote {
        words.push(format!("--remote={}", name(clap::ValueEnum::to_possible_value(&remote))));
    }
    for workflow in &sources.ci_workflow {
        words.extend(["--ci-workflow".to_owned(), workflow.clone()]);
    }
    for artifact in &sources.artifact {
        words.extend(["--artifact".to_owned(), artifact.display().to_string()]);
    }
    if sources.in_place {
        words.push("--in-place".to_owned());
    }
    if let Some(workspace) = sources.workspace {
        words.extend(["--workspace".to_owned(), name(clap::ValueEnum::to_possible_value(&workspace))]);
    }
    if sources.regenerate {
        words.push("--regenerate".to_owned());
    }
    words
}
