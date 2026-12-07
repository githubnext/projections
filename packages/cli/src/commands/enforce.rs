//! `projections enforce`: structural verification of one revision. Each
//! selected projection is extracted, and its rules (`<id>.rules.yaml`, read
//! from the same revision) are enforced against the extraction.

use super::{Execution, Format, install_cancellation, present, reported};
use crate::{help_text, runtime, verification};
use anyhow::{Context, Result, ensure};
use clap::Args;
use serde_json::{Value, json};
use std::{io::Write, path::Path, path::PathBuf};

#[derive(Args)]
#[command(
    long_about = help_text::from_markdown(include_str!("help/enforce.long-about.md")),
    after_help = help_text::from_markdown(include_str!("help/enforce.after-help.md"))
)]
pub struct Enforce {
    /// Revision to extract and judge: a commit, branch, tag or working-tree [default: working-tree]
    pub revision: Option<String>,
    /// The projections whose rules to enforce [default: every one the revision defines with a rules file]
    #[arg(short = 'p', long = "projection", value_name = "ID")]
    pub projections: Vec<String>,
    /// Judge this extractor output (what the extractor writes to stdout) for the one projection instead of extracting; with it, no exception is found stale or loose
    #[arg(long, value_name = "FILE", conflicts_with = "revision")]
    pub from: Option<PathBuf>,
    /// Fail on an inconclusive rule, rather than warn
    #[arg(long)]
    pub strict: bool,
    /// Rewrite the working tree's rules files from this evaluation: remove stale exceptions, move renamed ones with their reasons, lower loose budgets and record the extractor's identity version
    #[arg(long, conflicts_with_all = ["revision", "from"])]
    pub record: bool,
    /// With --record, also add an exact exception, with an empty reason to write, for each violation no entry matches
    #[arg(long, requires = "record")]
    pub add: bool,
    #[command(flatten)]
    pub format: Format,
    #[command(flatten)]
    pub execution: Execution,
}

/// The overall enforcement of several: `fail`, then `warn`, else `pass`.
fn overall<'a>(levels: impl IntoIterator<Item = &'a str>) -> &'static str {
    let mut overall = "pass";
    for level in levels {
        match level {
            "fail" => return "fail",
            "warn" => overall = "warn",
            _ => {}
        }
    }
    overall
}

fn selected(runner: &runtime::Runner, reference: &str, ids: Vec<String>) -> Result<Vec<(String, runtime::RulesSource)>> {
    if ids.is_empty() {
        let mut found = Vec::new();
        for definition in runner.discover(reference)? {
            let id = definition["id"].as_str().context("Missing ID")?.to_owned();
            if let Some(source) = runner.rules_source(reference, &id)? {
                found.push((id, source));
            }
        }
        return Ok(found);
    }
    ids.into_iter()
        .map(|id| {
            let source = runner.rules_source(reference, &id)?.with_context(|| {
                format!("Projection {id} has no rules: write them in .github/projections/{id}.rules.yaml, beside its definition")
            })?;
            Ok((id, source))
        })
        .collect()
}

pub async fn enforce(directory: &Path, args: Enforce) -> Result<()> {
    let runner = args.execution.runner(directory)?;
    install_cancellation(&runner)?;
    let reference = args.revision.as_deref().unwrap_or("working-tree");
    let projections = selected(&runner, reference, args.projections)?;
    ensure!(
        args.from.is_none() || projections.len() == 1,
        "--from judges one projection's extraction: select it with -p"
    );
    let options = runtime::Verify {
        strict: args.strict,
        recording: args.record,
    };
    let mut documents = Vec::new();
    let mut recorded = Vec::new();
    for (id, source) in &projections {
        let verified = (|| -> Result<Value> {
            let document = match &args.from {
                Some(file) => runner.supplied(id, file)?,
                None => runner.show(id, reference, None)?,
            };
            if !args.record {
                return runtime::verify(id, source, &document, options);
            }
            let (line, text) = record_file(&runner, source, &document, args.add)?;
            recorded.push(line);
            // What the rewritten file says of the same extraction.
            let rewritten = runtime::RulesSource { text, ..source.clone() };
            runtime::verify(id, &rewritten, &document, options)
        })();
        documents.push(match verified {
            Ok(verification) => verification,
            Err(error) => {
                runner.check_cancelled()?;
                json!({"projection": id, "rules": {"path": source.path}, "enforcement": "fail", "error": runtime::diagnostic(&error)})
            }
        });
    }
    let enforcement = overall(documents.iter().map(|document| document["enforcement"].as_str().unwrap_or("fail")));
    let report = json!({"format": "projections.enforce", "version": 0, "enforcement": enforcement, "projections": documents});
    let text = || {
        let mut text = verification::enforce(&report);
        if projections.is_empty() {
            text = format!("No projection at {reference} has a rules file (.github/projections/<id>.rules.yaml).\n");
        }
        for line in &recorded {
            text.push_str(line);
        }
        text
    };
    if args.format.json || args.format.output.is_some() {
        present(&report, &args.format, String::new, &[])?;
        for line in &recorded {
            eprint!("{line}");
        }
    } else {
        std::io::stdout().lock().write_all(text().as_bytes())?;
    }
    reported(enforcement != "fail", || {
        "structural verification failed: a required rule has an unexcepted violation, a rule errs, or an exception is stale or loose".into()
    })
}

/// Rewrites one rules file in the working tree from its extraction.
fn record_file(runner: &runtime::Runner, source: &runtime::RulesSource, document: &Value, add: bool) -> Result<(String, String)> {
    let recording = runtime::record(source, document, add)?;
    let text = recording["text"].as_str().context("The recording has no text")?.to_owned();
    let path = runner.repository_root()?.join(&source.path);
    if text != source.text {
        std::fs::write(&path, &text).with_context(|| format!("Write {}", path.display()))?;
    }
    let count = |key: &str| recording[key].as_u64().unwrap_or_default();
    let mut line = format!(
        "Recorded {}: {} removed, {} moved, {} lowered, {} added.\n",
        source.path,
        count("removed"),
        count("moved"),
        count("lowered"),
        count("added")
    );
    if count("added") > 0 {
        line.push_str("  Write a reason for each added exception: the file doesn't load until every one has one.\n");
    }
    for undecided in recording["undecided"].as_array().into_iter().flatten() {
        let text = |key: &str| undecided[key].as_str().unwrap_or_default();
        line.push_str(&format!(
            "  {}: {} An entry matches it but doesn't accept it: {} ({}). Decide by hand.\n",
            text("rule"),
            text("message"),
            text("exception"),
            text("why")
        ));
    }
    Ok((line, text))
}
