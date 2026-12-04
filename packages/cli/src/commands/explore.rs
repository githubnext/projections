//! `explore` and `adopt`: finding the projections that apply, and keeping them.

use std::{
    io::{self, IsTerminal, Write},
    path::Path,
};

use anyhow::{Result, bail};
use clap::Args;
use serde_json::{Value, json};

use super::{install_cancellation, output, reported};
use crate::{help_text, runtime::Runner};

#[derive(Args)]
#[command(
    long_about = help_text::from_markdown(include_str!("help/explore.long-about.md")),
    after_help = help_text::from_markdown(include_str!("help/explore.after-help.md"))
)]
pub struct Explore {
    /// Print only the candidates
    #[arg(long, conflicts_with = "sweep")]
    pub list: bool,
    /// Try the candidates (and the projections already adopted) on recent changes and print what each shows
    #[arg(long)]
    pub sweep: bool,
    /// With --sweep, the projections to try [default: the candidates and adopted projections]
    #[arg(short = 'p', long = "projection", value_name = "ID", requires = "sweep")]
    pub projections: Vec<String>,
    /// The recent changes to sweep: merges into the current branch when it takes changes by merging, else first-parent commits (1-100)
    #[arg(long, value_name = "N", default_value_t = crate::sweep::DEFAULT_LAST as u16, value_parser = clap::value_parser!(u16).range(1..=100))]
    pub last: u16,
    /// Spread the --last changes evenly across every change since this date (2026-11-01) or duration (30d, 2w, 3m), not just the latest ones: for a busy repository, whose last 100 merges may span only hours
    #[arg(long, value_name = "DATE|DURATION", requires = "sweep")]
    pub since: Option<String>,
    /// Extractor processes to run at once
    #[arg(long, value_name = "N", default_value_t = crate::sweep::DEFAULT_CONCURRENCY as u8, value_parser = clap::value_parser!(u8).range(1..=8))]
    pub concurrency: u8,
    /// With --list or --sweep, print JSON
    #[arg(long)]
    pub json: bool,
    /// With --sweep, print JSON Lines as the sweep goes: a line per candidate and per change as each finishes, each written at once, then the --json document as the last line
    #[arg(long, requires = "sweep")]
    pub json_lines: bool,
    /// With --sweep, let candidates and projections that run repository code run
    #[arg(long, requires = "sweep")]
    pub trust: bool,
}

pub async fn explore(directory: &Path, args: Explore) -> Result<()> {
    let runner = Runner::at_checkout(directory.to_path_buf(), false);
    let root = runner.repository_root()?;
    let candidates = crate::explore::candidates(&runner, &root)?;
    if args.sweep {
        return explore_sweep(&root, args, candidates);
    }
    if args.list && args.json {
        return output(
            &json!({"format": "projections.explore", "version": 0, "candidates": candidates}),
            None,
            32 * 1024 * 1024,
        );
    }
    let mut out = io::stdout().lock();
    out.write_all(crate::explore::text(&candidates).as_bytes())?;
    if !args.list && !candidates.is_empty() {
        writeln!(
            out,
            "Run `projections explore --sweep` to try them on recent changes, or `projections adopt <id>...` to keep the useful ones."
        )?;
    }
    Ok(())
}

#[derive(Args)]
#[command(
    about = "Keep explored projections: write their definitions and bookmark their best changes",
    long_about = help_text::from_markdown(include_str!("help/adopt.long-about.md")),
    after_help = help_text::from_markdown(include_str!("help/adopt.after-help.md"))
)]
pub struct Adopt {
    /// The candidates to adopt (see projections explore --list), or built-in extractor IDs
    #[arg(value_name = "ID", required = true)]
    pub projections: Vec<String>,
    /// Bookmark each projection's N most-changed recent changes (0 sweeps nothing)
    #[arg(long, value_name = "N", default_value_t = 3, value_parser = clap::value_parser!(u8).range(0..=20))]
    pub bookmarks: u8,
    /// The recent changes to look for them in (1-100) [default: as many as the latest `explore --sweep` swept, else 20]
    #[arg(long, value_name = "N", value_parser = clap::value_parser!(u16).range(1..=100))]
    pub last: Option<u16>,
    /// Spread those changes evenly across every change since this date or duration, as `explore --sweep --since` does [default: the latest sweep's]
    #[arg(long, value_name = "DATE|DURATION")]
    pub since: Option<String>,
    /// Print what would be written, writing nothing
    #[arg(long)]
    pub dry_run: bool,
    /// Let candidates that run repository code extract, to find their bookmarks
    #[arg(long)]
    pub trust: bool,
    /// Print the result as JSON
    #[arg(long)]
    pub json: bool,
}

pub fn adopt(directory: &Path, args: Adopt) -> Result<()> {
    use crate::{explore, onboard, sweep};
    let runner = Runner::at_checkout(directory.to_path_buf(), args.trust);
    install_cancellation(&runner)?;
    let root = runner.repository_root()?;
    let candidates = explore::adoptable(&runner, &root, &args.projections)?;
    // Fails early on an unknown or adopted ID, before any sweep.
    onboard::adopt(&root, &candidates, &args.projections, &[], None, true)?;
    let mut highlights = Vec::new();
    let mut notes = Vec::new();
    if args.bookmarks > 0 {
        // Unset, the range is the latest sweep's: its --last and its --since.
        let recorded = sweep::recorded(&runner).filter(|_| args.last.is_none() && args.since.is_none());
        let (last, since) = match (&recorded, args.last) {
            (Some((last, since)), _) => {
                if *last != sweep::DEFAULT_LAST || since.is_some() {
                    notes.push(format!(
                        "Bookmarks are from {}, matching the latest sweep; use --last or --since to change it",
                        since.as_ref().map_or_else(
                            || format!("the last {last} changes"),
                            |since| format!("{last} {} since {since}", if *last == 1 { "change" } else { "changes" })
                        )
                    ));
                }
                (*last, since.clone())
            }
            (None, last) => (last.map_or(sweep::DEFAULT_LAST, usize::from), args.since.clone()),
        };
        let window = since.as_deref().map(sweep::since).transpose()?;
        let changes = sweep::changes(&runner, &root, last, window.as_deref())?;
        notes.extend(match &window {
            None => sweep::shallow_note(&runner, &root, changes.len(), last),
            Some(_) => sweep::shallow_window_note(&runner, &root),
        });
        notes.extend(sweep::history_note(&changes));
        if !changes.is_empty() {
            let trial = Runner::new(root.clone(), args.trust).with_trials(explore::trials(&candidates))?;
            install_cancellation(&trial)?;
            let rows = std::sync::Mutex::new(Vec::new());
            let cells = std::sync::Mutex::new(Vec::new());
            let cache = sweep::Cache::default();
            let progress = SweepProgress::new(changes.len());
            sweep::run(
                &trial,
                sweep::Request {
                    projections: args.projections.clone(),
                    changes: changes.clone(),
                    cache: &cache,
                    concurrency: sweep::DEFAULT_CONCURRENCY,
                },
                &|row| rows.lock().unwrap().push(row),
                &|cell| {
                    let mut cells = cells.lock().unwrap();
                    cells.push(cell.value);
                    progress.report(&rows.lock().unwrap(), cells.len());
                },
            )?;
            let cells = cells.into_inner().unwrap();
            progress.finish(!cells.is_empty());
            for row in rows.into_inner().unwrap() {
                let id = row["projection"].as_str().unwrap_or_default();
                if row["status"] != "ready" {
                    notes.push(format!("{id} has no bookmarks: {}", row["error"].as_str().unwrap_or_default()));
                    continue;
                }
                let found = onboard::bookmarks::highlights(id, &changes, &cells, usize::from(args.bookmarks));
                let mine: Vec<&Value> = cells.iter().filter(|cell| cell["projection"] == id).collect();
                if found.is_empty() && !mine.is_empty() && mine.iter().all(|cell| cell["status"] == "failed") {
                    notes.push(format!(
                        "{id} has no bookmarks: it failed on every one of the last {} changes: {}",
                        changes.len(),
                        sweep::failure_reason(mine[0])
                    ));
                } else if found.is_empty() {
                    notes.push(format!(
                        "{id} showed no change in the last {} changes, so nothing was bookmarked",
                        changes.len()
                    ));
                }
                highlights.extend(found);
            }
        }
    }
    let result = onboard::adopt(&root, &candidates, &args.projections, &highlights, None, args.dry_run)?;
    if args.json {
        let mut result = result;
        result["notes"] = json!(notes);
        return output(&result, None, 32 * 1024 * 1024);
    }
    let mut text = onboard::text(&result, args.dry_run);
    for note in notes {
        text.push_str(&format!("note: {note}\n"));
    }
    text.push_str(if args.dry_run {
        "\nNothing was written. Adopt them: rerun without --dry-run.\n"
    } else {
        "\nCommit these files. See one in the viewer: `projections view show -p <id> --open`. Add them to CI with your coding agent: `projections help agents ci`.\n"
    });
    io::stdout().lock().write_all(text.as_bytes())?;
    Ok(())
}

/// `explore --sweep`: each projection across recent changes, in the terminal.
fn explore_sweep(root: &Path, args: Explore, candidates: Vec<Value>) -> Result<()> {
    use crate::sweep;
    let runner = Runner::new(root.to_path_buf(), args.trust).with_trials(crate::explore::trials(&candidates))?;
    install_cancellation(&runner)?;
    let projections = if args.projections.is_empty() {
        sweep::projections(&runner, &candidates)?
    } else {
        args.projections
    };
    let last = usize::from(args.last);
    let window = args.since.as_deref().map(sweep::since).transpose()?;
    let changes = sweep::changes(&runner, root, last, window.as_deref())?;
    // A shallow clone's missing history, then how sparsely a window was swept.
    let mut notes: Vec<String> = match &window {
        None => sweep::shallow_note(&runner, root, changes.len(), last),
        Some(_) => sweep::shallow_window_note(&runner, root),
    }
    .into_iter()
    .collect();
    if changes.is_empty() {
        bail!(
            "{}",
            notes.pop().unwrap_or_else(|| match &args.since {
                Some(since) => format!("No changes since {since} to sweep: try a longer --since"),
                None => "This repository has no changes to sweep yet: it needs at least two commits".to_owned(),
            })
        );
    }
    notes.extend(sweep::history_note(&changes));
    notes.extend(
        window
            .as_deref()
            .and_then(|window| sweep::window_note(&runner, root, window, changes.len())),
    );
    for note in &notes {
        eprintln!("projections: note: {note}");
    }
    if let Err(error) = sweep::record(&runner, last, args.since.as_deref()) {
        eprintln!("projections: warning: {error:#}");
    }
    let cache = sweep::Cache::default();
    let progress = SweepProgress::new(changes.len());
    let lines = args.json_lines.then(|| SweepLines::new(changes.len()));
    if let Some(lines) = &lines {
        lines.write(json!({"type": "start", "format": "projections.sweep", "version": 0,
            "changes": changes.iter().map(sweep::Change::json).collect::<Vec<_>>(), "notes": notes}));
    }
    let rows = std::sync::Mutex::new(Vec::new());
    let cells = std::sync::Mutex::new(Vec::new());
    sweep::run(
        &runner,
        sweep::Request {
            projections,
            changes: changes.clone(),
            cache: &cache,
            concurrency: usize::from(args.concurrency),
        },
        &|row| {
            if let Some(lines) = &lines {
                lines.row(&row);
            }
            rows.lock().unwrap().push(row);
        },
        &|cell| {
            let mut cells = cells.lock().unwrap();
            cells.push(cell.value);
            if let Some(lines) = &lines {
                lines.cell(&rows.lock().unwrap(), &cells);
            }
            progress.report(&rows.lock().unwrap(), cells.len());
        },
    )?;
    let (rows, cells) = (rows.into_inner().unwrap(), cells.into_inner().unwrap());
    progress.finish(!cells.is_empty());
    let json_output = args.json || args.json_lines;
    if json_output {
        // Rows best signal first, each ready one with its signal.
        let rows: Vec<Value> = sweep::signal::ranked(&rows, &cells.iter().collect::<Vec<_>>())
            .into_iter()
            .map(|(row, tally)| signalled(row, tally))
            .collect();
        let mut document = json!({"format": "projections.sweep", "version": 0,
            "changes": changes.iter().map(sweep::Change::json).collect::<Vec<_>>(),
            "projections": rows, "cells": cells, "notes": notes});
        match &lines {
            Some(lines) => {
                // Candidates the sweep stopped before finishing (it was cancelled), as they stand.
                for row in document["projections"].as_array().into_iter().flatten() {
                    lines.finished(row);
                }
                document["type"] = json!("summary");
                lines.write(document);
                lines.result()?;
            }
            None => output(&document, None, 32 * 1024 * 1024)?,
        }
    } else {
        io::stdout().lock().write_all(sweep::text(&changes, &rows, &cells).as_bytes())?;
        println!("\nSee and tune them on these changes: projections explore. Keep the useful ones: projections adopt <id>...");
    }
    reported(!sweep::every_cell_failed(&cells), || {
        if json_output {
            sweep::failures(&cells).unwrap_or_default()
        } else {
            String::new()
        }
    })
}

/// A projection row with its tally across the sweep, when it was ready: its `signal`, and how many changes it
/// `changed`, only moved versions (`versionOnly`) and `failed` on.
fn signalled(row: &Value, tally: Option<crate::sweep::signal::Tally>) -> Value {
    let mut row = row.clone();
    if let Some(tally) = tally {
        row["signal"] = json!(tally.signal.name());
        row["changed"] = json!(tally.changed);
        row["versionOnly"] = json!(tally.versions);
        row["failed"] = json!(tally.failed);
    }
    row
}

/// `explore --sweep --json-lines`: the sweep on stdout as JSON Lines while it runs, so a long sweep shows its
/// results as they come and a killed one leaves those it finished. Each line is written whole and flushed at once:
/// a `start` line with the changes and notes; a `cell` line per projection and change; a `projection` line per
/// candidate once it's finished (at once when it can't run, else after its last change, with its signal so far);
/// then the `summary`, the `--json` document.
struct SweepLines {
    changes: usize,
    /// Candidates whose `projection` line was written.
    finished: std::sync::Mutex<std::collections::BTreeSet<String>>,
    /// The first write that failed, reported once the sweep ends.
    error: std::sync::Mutex<Option<io::Error>>,
}

impl SweepLines {
    fn new(changes: usize) -> Self {
        Self {
            changes,
            finished: std::sync::Mutex::default(),
            error: std::sync::Mutex::default(),
        }
    }

    /// Writes `line` with its newline in one write, and flushes it.
    fn write(&self, line: Value) {
        let mut bytes = serde_json::to_vec(&line).expect("a JSON value serializes");
        bytes.push(b'\n');
        let mut stdout = io::stdout().lock();
        if let Err(error) = stdout.write_all(&bytes).and_then(|()| stdout.flush()) {
            self.error.lock().unwrap().get_or_insert(error);
        }
    }

    /// A projection's row: a candidate that can't run (it needs --trust, or failed to prepare) is finished.
    fn row(&self, row: &Value) {
        if row["status"] != "ready" {
            self.finished(row);
        }
    }

    /// The latest of `cells`, and its projection once it has a cell for every change.
    fn cell(&self, rows: &[Value], cells: &[Value]) {
        let Some(cell) = cells.last() else { return };
        let mut line = cell.clone();
        line["type"] = json!("cell");
        self.write(line);
        let id = cell["projection"].as_str().unwrap_or_default();
        if cells.iter().filter(|cell| cell["projection"] == id).count() < self.changes {
            return;
        }
        if let Some(row) = rows.iter().find(|row| row["projection"] == id) {
            self.finished(&signalled(row, Some(crate::sweep::signal::tally(id, cells))));
        }
    }

    /// Writes a candidate's `projection` line, unless it was written already.
    fn finished(&self, row: &Value) {
        let id = row["projection"].as_str().unwrap_or_default().to_owned();
        if self.finished.lock().unwrap().insert(id) {
            let mut line = row.clone();
            line["type"] = json!("projection");
            self.write(line);
        }
    }

    /// Whether every line was written.
    fn result(&self) -> Result<()> {
        match self.error.lock().unwrap().take() {
            Some(error) => Err(error.into()),
            None => Ok(()),
        }
    }
}

/// A sweep's progress on stderr, as its cells come in: a terminal sees a counter; anything else (an agent reading
/// --json) a line per change swept.
struct SweepProgress {
    terminal: bool,
    changes: usize,
}

impl SweepProgress {
    fn new(changes: usize) -> Self {
        Self {
            terminal: io::stderr().is_terminal(),
            changes,
        }
    }

    /// Reports `swept` cells, given the sweep's projection rows so far.
    fn report(&self, rows: &[Value], swept: usize) {
        let ready = rows.iter().filter(|row| row["status"] == "ready").count();
        if self.terminal {
            eprint!("\rSwept {swept} of {}", ready * self.changes);
        } else if ready > 0 && swept.is_multiple_of(ready) {
            eprintln!("Swept {} of {} changes", swept / ready, self.changes);
        }
    }

    /// Ends the terminal's counter line, once it has shown one.
    fn finish(&self, reported: bool) {
        if self.terminal && reported {
            eprintln!();
        }
    }
}
