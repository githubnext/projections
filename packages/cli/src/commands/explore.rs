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
    /// With --sweep, the projections to try [default: the candidates and adopted projections, at most 5 of each extractor's per-project candidates]
    #[arg(short = 'p', long = "projection", value_name = "ID", requires = "sweep")]
    pub projections: Vec<String>,
    /// With --sweep, try every candidate, not only the 5 of each extractor's per-project candidates whose files the swept changes touched most
    #[arg(long, requires = "sweep", conflicts_with = "projections")]
    pub all: bool,
    /// The recent changes to sweep: the current branch's last first-parent commits, each merge or squash one change (1-100)
    #[arg(long, value_name = "N", default_value_t = crate::sweep::DEFAULT_LAST as u16, value_parser = clap::value_parser!(u16).range(1..=100))]
    pub last: u16,
    /// Spread the --last changes evenly across every change since this date (2026-11-01) or duration (30d, 2w, 3m), not just the latest ones: for a busy repository, whose last 100 changes may span only hours
    #[arg(long, value_name = "DATE|DURATION", requires = "sweep")]
    pub since: Option<String>,
    /// Extractor processes to run at once
    #[arg(long, value_name = "N", default_value_t = crate::sweep::DEFAULT_CONCURRENCY as u8, value_parser = clap::value_parser!(u8).range(1..=8))]
    pub concurrency: u8,
    /// With --list or --sweep, print JSON
    #[arg(long)]
    pub json: bool,
    /// With --sweep, print JSON Lines as the sweep goes: a line per candidate and per change as each finishes, each flushed at once, then the --json document as the last line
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
    /// Spread those changes evenly across every change since this date or duration, as `explore --sweep --since` does; the latest sweep's own, while HEAD hasn't moved, means the very changes it swept [default: the latest sweep's]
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
    let mut skipped = Vec::new();
    let mut notes = Vec::new();
    if args.bookmarks > 0 {
        // Unset, the range is the latest sweep's: the very changes it swept, while HEAD hasn't moved.
        let sweep::Adopting {
            changes,
            notes: said,
            span,
        } = sweep::adopt_changes(&runner, &root, args.last, args.since.as_deref())?;
        notes.extend(said);
        notes.extend(sweep::history_note(&changes));
        if !changes.is_empty() {
            let trial = Runner::new(root.clone(), args.trust).with_trials(explore::trials(&candidates))?;
            install_cancellation(&trial)?;
            let rows = std::sync::Mutex::new(Vec::new());
            let cells = std::sync::Mutex::new(Vec::new());
            let cache = sweep::Cache::default();
            let results = sweep::results::latest(&runner);
            let progress = SweepProgress::new(changes.len());
            let swept = sweep::run(
                &trial,
                sweep::Request {
                    projections: args.projections.clone(),
                    changes: changes.clone(),
                    cache: &cache,
                    concurrency: sweep::DEFAULT_CONCURRENCY,
                    stop_on_timeouts: false,
                    reuse: results.as_ref(),
                },
                &|row| rows.lock().unwrap().push(row),
                &|cell| {
                    let mut cells = cells.lock().unwrap();
                    progress.report(&rows.lock().unwrap(), &cell);
                    cells.push(cell.value);
                },
            )?;
            let cells = cells.into_inner().unwrap();
            progress.finish();
            // What adopt swept itself is kept beside the sweep's results, so running it again (after --dry-run,
            // say) reuses it.
            let kept = sweep::Results::new(&swept.digests, &cells);
            let kept = results.clone().map_or(kept.clone(), |results| results.with(kept));
            if let Err(error) = sweep::results::keep(&runner, &kept) {
                eprintln!("projections: warning: {error:#}");
            }
            // Said on stderr whatever the output, so a person and an agent reading --json both see it.
            for note in sweep::results::notes(&swept.reuse, results.as_ref())
                .into_iter()
                .chain(swept.notes.iter().cloned())
            {
                eprintln!("projections: note: {note}");
                if args.json {
                    notes.push(note);
                }
            }
            for row in rows.into_inner().unwrap() {
                let id = row["projection"].as_str().unwrap_or_default();
                if row["status"] != "ready" {
                    notes.push(format!("{id} has no bookmarks: {}", row["error"].as_str().unwrap_or_default()));
                    continue;
                }
                let found = onboard::bookmarks::highlights(id, &changes, &cells, usize::from(args.bookmarks));
                let mine: Vec<&Value> = cells.iter().filter(|cell| cell["projection"] == id).collect();
                if found.found.is_empty() && !found.skipped.is_empty() {
                    notes.push(format!("{id} has no bookmarks: every change it showed was too large to read"));
                } else if found.found.is_empty() && !mine.is_empty() && mine.iter().all(|cell| cell["status"] == "failed") {
                    notes.push(format!(
                        "{id} has no bookmarks: it failed on every one of {span}: {}",
                        sweep::failure_reason(mine[0])
                    ));
                } else if found.found.is_empty() && mine.iter().any(|cell| cell["versionOnly"] == true) {
                    notes.push(format!(
                        "{id} only moved versions in the last {} changes (a dependency or action bump), so nothing was bookmarked",
                        changes.len()
                    ));
                } else if found.found.is_empty() {
                    notes.push(format!("{id} showed no change in {span}, so nothing was bookmarked"));
                }
                highlights.extend(found.found);
                skipped.extend(found.skipped);
            }
        }
    }
    let mut result = onboard::adopt(&root, &candidates, &args.projections, &highlights, None, args.dry_run)?;
    // Said once, on stderr whatever the output, when the bookmarks it writes (or would) are ignored.
    let writes_bookmarks = result["files"]
        .as_array()
        .into_iter()
        .flatten()
        .any(|file| file["path"] == crate::project::path(crate::project::BOOKMARKS).as_str());
    if let Some(ignored) = writes_bookmarks.then(|| onboard::bookmarks::ignored(&runner, &root)).flatten() {
        eprintln!("projections: warning: {ignored}");
        if args.json {
            notes.push(ignored);
        }
    }
    result["skipped"] = json!(skipped.iter().map(onboard::bookmarks::Skipped::json).collect::<Vec<_>>());
    if !skipped.is_empty() {
        let mut lines: String = skipped.iter().map(|skipped| format!("{}\n", skipped.line())).collect();
        lines.push_str(&format!(
            "Changes too large to read aren't bookmarked: over {} changed items, or past the renderers' limits.\n",
            onboard::bookmarks::MAX_CHANGED_ITEMS
        ));
        io::stderr().lock().write_all(lines.as_bytes())?;
    }
    if args.json {
        let mut document = json!({"format": "projections.adopt", "version": 0});
        document
            .as_object_mut()
            .unwrap()
            .extend(result.as_object().cloned().unwrap_or_default());
        document["notes"] = json!(notes);
        return output(&document, None, 32 * 1024 * 1024);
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
    let requested = !args.projections.is_empty();
    let mut projections = if requested {
        args.projections
    } else {
        sweep::projections(&runner, &candidates)?
    };
    let last = usize::from(args.last);
    // Resolved once, here: adopt reads the same window, and these very changes, however much later it runs.
    let window = args
        .since
        .as_deref()
        .map(|since| sweep::Window::resolve(&runner, root, since))
        .transpose()?;
    let changes = sweep::changes(&runner, root, last, window.as_ref())?;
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
            .as_ref()
            .and_then(|window| sweep::window_note(&runner, root, window, changes.len())),
    );
    // Of each extractor's per-project candidates, those the changes touched most, ranked by Git alone.
    let capped = if requested || args.all {
        crate::explore::cap::Capped::default()
    } else {
        crate::explore::cap::select(&candidates, &crate::explore::cap::changed_files(&runner, root, &changes)?)
    };
    projections.retain(|id| !capped.ids().contains(&id.as_str()));
    notes.extend(capped.note(changes.len()));
    for note in &notes {
        eprintln!("projections: note: {note}");
    }
    let head = runner.resolve(root, "HEAD").ok();
    if let Err(error) = sweep::record(&runner, &sweep::Range::new(last, window.clone(), head, &changes)) {
        eprintln!("projections: warning: {error:#}");
    }
    let cache = sweep::Cache::default();
    let progress = SweepProgress::new(changes.len());
    let lines = sweep::Lines::start(
        args.json_lines,
        json!({"changes": changes.iter().map(sweep::Change::json).collect::<Vec<_>>(),
            "notSwept": capped.not_swept, "notes": notes}),
        capped.touched.clone(),
        runner.cancel.clone(),
    );
    let rows = std::sync::Mutex::new(Vec::new());
    let cells = std::sync::Mutex::new(Vec::new());
    let swept = sweep::run(
        &runner,
        sweep::Request {
            projections,
            changes: changes.clone(),
            cache: &cache,
            concurrency: usize::from(args.concurrency),
            reuse: None,
            stop_on_timeouts: true,
        },
        &|row| {
            lines.row(&row);
            sweep::keep_row(&rows, row);
        },
        &|cell| {
            let mut cells = cells.lock().unwrap();
            progress.report(&rows.lock().unwrap(), &cell);
            cells.push(cell.value);
            lines.cell(&rows.lock().unwrap(), &cells);
        },
    )?;
    let (rows, cells) = (rows.into_inner().unwrap(), cells.into_inner().unwrap());
    progress.finish();
    sweep::warn_timed_out(&rows);
    for note in &swept.notes {
        eprintln!("projections: note: {note}");
    }
    notes.extend(swept.notes.iter().cloned());
    // For `adopt`, which reuses the cells that still match rather than sweeping them again.
    if let Err(error) = sweep::results::keep(&runner, &sweep::Results::new(&swept.digests, &cells)) {
        eprintln!("projections: warning: {error:#}");
    }
    let json_output = args.json || args.json_lines;
    if json_output {
        // Rows best signal first, each ready one with its signal.
        let rows: Vec<Value> = sweep::signal::ranked(&rows, &cells.iter().collect::<Vec<_>>())
            .into_iter()
            .map(|(row, tally)| sweep::signalled(row, tally, &capped.touched))
            .collect();
        let document = json!({"format": "projections.sweep", "version": 0,
            "changes": changes.iter().map(sweep::Change::json).collect::<Vec<_>>(),
            "projections": rows, "notSwept": capped.not_swept, "cells": cells, "notes": notes});
        if args.json_lines {
            lines.summary(document)?;
        } else {
            output(&document, None, 32 * 1024 * 1024)?;
        }
    } else {
        io::stdout().lock().write_all(sweep::text(&changes, &rows, &cells).as_bytes())?;
        io::stdout().lock().write_all(capped.text(changes.len()).as_bytes())?;
        println!("\nSee and tune them on these changes: projections explore. Keep the useful ones: projections adopt <id>...");
    }
    // The text already said why; JSON output says it on stderr.
    reported(!sweep::every_cell_failed(&cells), || {
        sweep::failures(&cells).filter(|_| json_output).unwrap_or_default()
    })
}

/// A sweep's progress on stderr, as its cells come in: a terminal sees a counter; anything else (an agent reading
/// --json) a line per change swept. Only cells actually swept count: those reused from the latest sweep's results
/// (all reported before any is swept) are left out, and so are the changes they cover whole, which the reuse notes
/// count once instead.
struct SweepProgress {
    terminal: bool,
    changes: usize,
    state: std::sync::Mutex<Progress>,
}

/// What a sweep's progress has seen so far.
#[derive(Default)]
struct Progress {
    /// Cells reused, and swept.
    reused: usize,
    swept: usize,
    /// Each change's cells so far, by its commit: reused, and swept.
    cells: std::collections::HashMap<String, (usize, usize)>,
    /// Changes every ready projection has a cell on, at least one of them swept.
    finished: usize,
    /// Whether the terminal's counter line was shown.
    shown: bool,
}

impl SweepProgress {
    fn new(changes: usize) -> Self {
        Self {
            terminal: io::stderr().is_terminal(),
            changes,
            state: std::sync::Mutex::default(),
        }
    }

    /// Reports `cell`, given the sweep's projection rows so far.
    fn report(&self, rows: &[Value], cell: &crate::sweep::Cell) {
        let ready = rows.iter().filter(|row| row["status"] == "ready").count();
        let mut state = self.state.lock().unwrap_or_else(|error| error.into_inner());
        let after = cell.value["after"].as_str().unwrap_or_default().to_owned();
        let counted = state.cells.entry(after).or_default();
        if cell.reused {
            counted.0 += 1;
            state.reused += 1;
            return;
        }
        counted.1 += 1;
        let finished = counted.0 + counted.1 == ready;
        state.swept += 1;
        state.finished += usize::from(finished);
        // Changes some projection still needs swept: those whose reused cells don't cover every ready projection.
        let reused_whole = state.cells.values().filter(|(reused, _)| *reused >= ready).count();
        let changes = self.changes - reused_whole;
        if self.terminal {
            eprint!("\rSwept {} of {}", state.swept, (ready * self.changes).saturating_sub(state.reused));
            state.shown = true;
        } else if finished {
            eprintln!(
                "Swept {} of {changes} {}",
                state.finished,
                if changes == 1 { "change" } else { "changes" }
            );
        }
    }

    /// Ends the terminal's counter line, once it has shown one.
    fn finish(&self) {
        if self.terminal && self.state.lock().unwrap_or_else(|error| error.into_inner()).shown {
            eprintln!();
        }
    }
}
