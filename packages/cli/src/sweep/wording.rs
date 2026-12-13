//! What a sweep's signals mean, in words: a projection's note under its row ([`note`]), and the closing advice
//! ([`advice`]).

use super::Change;
use super::signal::{Signal, Tally, of_row};
use serde_json::Value;

/// What a tally means, in words, when it means something: why a noisy
/// projection is likely noise, that a quiet one showed nothing, and that one
/// that failed isn't judged.
pub fn note(tally: &Tally) -> Option<String> {
    match tally.signal {
        Signal::Blocked => Some(format!(
            "{}{}, so it can't run here as defined, whatever explore predicted: meet what the error says, then sweep it again with -p",
            match tally.failed + tally.failed_beyond_hints {
                1 => "its only extraction failed".to_owned(),
                count => format!("every one of its {count} extractions failed"),
            },
            match tally.failed_beyond_hints {
                0 => String::new(),
                1 if tally.failed == 0 => " (on a change outside its relevance hints)".to_owned(),
                outside => format!(" ({outside} on changes outside its relevance hints)"),
            }
        )),
        Signal::Failed => Some(format!(
            "failed on every one of these {} changes, so it shows nothing yet: fix the failure and sweep again",
            tally.swept()
        )),
        Signal::Partial => Some(format!(
            "failed on {} of {} changes, so it isn't judged: fix the failures and sweep again",
            tally.failed,
            tally.swept()
        )),
        Signal::Noisy => Some(format!(
            "likely noise: it changed on {} of {} changes{}, so it doesn't single out the ones that reshape what it shows. \
             Adopt it only if every change really does; for a custom extractor, look for data that changes for unrelated reasons",
            tally.changed,
            tally.judged,
            touched_text(tally)
        )),
        Signal::Quiet if tally.changed_beyond_hints > 0 => Some(
            "changed only on changes outside its relevance hints, which don't count toward its signal: widen its definition's `relevance` (below) and sweep again"
                .to_owned(),
        ),
        Signal::Quiet if tally.touch.is_some_and(|touch| touch.touching == 0) && tally.beyond_hints + tally.failed_beyond_hints > 0 => {
            Some(format!(
                "none of these {} changes touched its relevance hints{}: nothing to show unless older or other changes touch what it reads (--since sweeps more)",
                tally.touch.map_or(0, |touch| touch.window),
                checked_outside(tally)
            ))
        }
        Signal::Quiet if tally.touch.is_some_and(|touch| touch.touching == 0) => Some(format!(
            "none of these {} changes touched its files, so it wasn't extracted: nothing to show unless older or other changes touch what it reads (--since sweeps more)",
            tally.touch.map_or(0, |touch| touch.window)
        )),
        Signal::Quiet if tally.bots > 0 => Some(format!(
            "changed only on bot updates ({} of them), never on the {} other changes: nothing characteristic to show",
            tally.bots,
            tally.judged - tally.bots_judged
        )),
        Signal::Quiet if tally.versions > 0 => Some(format!(
            "only versions changed on these {} changes (a dependency or action bump on {} of them): nothing structural to show",
            tally.judged, tally.versions
        )),
        Signal::Quiet => Some(format!(
            "never changed on these {} changes{}: nothing to show unless older or larger changes touch what it reads (--last N sweeps more)",
            tally.judged,
            touched_text(tally)
        )),
        Signal::Rare => Some(format!(
            "changes only on a few changes{}, likely the structural ones: worth a look",
            touched_text(tally)
        )),
        Signal::Unknown if tally.nothing_judged() && tally.outside() > 0 => Some(format!(
            "what it describes isn't on both sides of any of these changes ({}), so it isn't judged: --last N or --since sweeps more",
            tally.presence_text().unwrap_or_default()
        )),
        Signal::Unknown if tally.outside() > 0 => Some(format!(
            "what it describes isn't on both sides of most of these changes ({}), so it isn't judged: --last N sweeps more",
            tally.presence_text().unwrap_or_default()
        )),
        Signal::Unknown => Some(format!(
            "swept on only {} {}{}, too few to judge (it takes {}): --last N sweeps more",
            tally.swept(),
            if tally.swept() == 1 { "change" } else { "changes" },
            touched_text(tally),
            super::signal::JUDGED_FROM
        )),
        Signal::Steady => None,
    }
}

/// How often changes touch a sampling projection, said after its change rate: `, sampled from the 49 of 475 that
/// touched its files`; nothing when every change touches it.
fn touched_text(tally: &Tally) -> String {
    match tally.touch {
        Some(touch) if touch.touching < touch.window => {
            format!(", sampled from the {} of {} that touched its files", touch.touching, touch.window)
        }
        _ => String::new(),
    }
}

/// The closing advice for a ranked sweep: which projections are worth a look,
/// which are likely noise, which never changed and which failed.
pub fn advice(ranked: &[(&Value, Option<Tally>)]) -> String {
    let names = |wanted: &[Signal]| -> Vec<&str> {
        ranked
            .iter()
            .filter(|(_, tally)| tally.is_some_and(|tally| wanted.contains(&tally.signal)))
            .filter_map(|(row, _)| row["projection"].as_str())
            .collect()
    };
    let mut lines = Vec::new();
    let worth = names(&[Signal::Rare, Signal::Steady]);
    if !worth.is_empty() {
        lines.push(format!("Worth a look: {}.", worth.join(", ")));
    }
    let noisy = names(&[Signal::Noisy]);
    if !noisy.is_empty() {
        lines.push(format!("Likely noise (changed on nearly every change): {}.", noisy.join(", ")));
    }
    let quiet = |bumped: bool| -> Vec<&str> {
        ranked
            .iter()
            .filter(|(_, tally)| {
                tally.is_some_and(|tally| {
                    tally.signal == Signal::Quiet && tally.bots == 0 && tally.changed_beyond_hints == 0 && (tally.versions > 0) == bumped
                })
            })
            .filter_map(|(row, _)| row["projection"].as_str())
            .collect()
    };
    let bumped = quiet(true);
    if !bumped.is_empty() {
        lines.push(format!(
            "Only versions changed (dependency or action bumps): {}.",
            bumped.join(", ")
        ));
    }
    let botted = names_where(ranked, |tally| tally.signal == Signal::Quiet && tally.bots > 0);
    if !botted.is_empty() {
        lines.push(format!("Changed only on bot updates: {}.", botted.join(", ")));
    }
    let missed = names_where(ranked, |tally| {
        tally.signal == Signal::Quiet && tally.bots == 0 && tally.changed_beyond_hints > 0
    });
    if !missed.is_empty() {
        lines.push(format!(
            "Changed only outside their relevance hints (widen them and sweep again): {}.",
            missed.join(", ")
        ));
    }
    let quiet = quiet(false);
    if !quiet.is_empty() {
        lines.push(format!("Never changed here: {}.", quiet.join(", ")));
    }
    let failed = |signal: Signal| -> Vec<String> {
        ranked
            .iter()
            .filter_map(|(row, tally)| Some((row["projection"].as_str()?, tally.filter(|tally| tally.signal == signal)?)))
            .map(|(id, tally)| format!("{id} ({})", tally.failed_text()))
            .collect()
    };
    let partial = failed(Signal::Partial);
    if !partial.is_empty() {
        lines.push(format!("Failed on some changes, so not judged: {}.", partial.join(", ")));
    }
    let failed = failed(Signal::Failed);
    if !failed.is_empty() {
        lines.push(format!("Failed on every change: {}.", failed.join(", ")));
    }
    let blocked = names(&[Signal::Blocked]);
    if !blocked.is_empty() {
        lines.push(format!(
            "Blocked (every extraction failed, so they can't run here as defined; adopt skips them): {}.",
            blocked.join(", ")
        ));
    }
    let unmet: Vec<&str> = ranked
        .iter()
        .filter(|(row, _)| super::needs::left_out(row))
        .filter_map(|(row, _)| row["projection"].as_str())
        .collect();
    if !unmet.is_empty() {
        lines.push(format!(
            "Not swept, as explore found they can't run yet (do what each needs, or name one with -p to sweep it anyway): {}.",
            unmet.join(", ")
        ));
    }
    let unswept: Vec<&str> = ranked
        .iter()
        .filter(|(row, tally)| tally.is_none() && of_row(row, None) == Some(Signal::Failed))
        .filter_map(|(row, _)| row["projection"].as_str())
        .collect();
    if !unswept.is_empty() {
        lines.push(format!("Failed before sweeping any change: {}.", unswept.join(", ")));
    }
    if worth.is_empty() && !(noisy.is_empty() && quiet.is_empty() && bumped.is_empty() && botted.is_empty()) {
        lines.push(
            "None of these singles out particular changes: build a projection of what this repository is about (projections help agents create-projection)."
                .to_owned(),
        );
    }
    lines.iter().map(|line| format!("{line}\n")).collect()
}

/// The projections whose tallies `wanted` accepts, in ranked order.
fn names_where<'a>(ranked: &[(&'a Value, Option<Tally>)], wanted: impl Fn(&Tally) -> bool) -> Vec<&'a str> {
    ranked
        .iter()
        .filter(|(_, tally)| tally.as_ref().is_some_and(&wanted))
        .filter_map(|(row, _)| row["projection"].as_str())
        .collect()
}

/// How the changes a quiet projection sampled outside its relevance hints went, when none changed it (that is said
/// first): `, and it didn't
/// change on the 1 sampled outside them`, and `, and it failed on 1 sampled outside them, which checked nothing`.
fn checked_outside(tally: &Tally) -> String {
    let mut text = String::new();
    if tally.beyond_hints > 0 {
        text.push_str(&format!(
            ", and it didn't change on the {} sampled outside them",
            tally.beyond_hints
        ));
    }
    if tally.failed_beyond_hints > 0 {
        text.push_str(&format!(
            ", and it failed on {} sampled outside them, which checked nothing",
            tally.failed_beyond_hints
        ));
    }
    text
}

/// What the changes a projection sampled outside its relevance hints (`beyond`, its `outsideHints` cells) say, when one
/// changed it: its hints miss files it reads.
pub fn beyond_hints(beyond: &[&Value], changes: &[Change]) -> Option<String> {
    let changed: Vec<String> = changes
        .iter()
        .filter(|change| {
            beyond
                .iter()
                .any(|cell| cell["after"] == change.after.as_str() && cell["status"] == "changed")
        })
        .map(Change::label)
        .collect();
    if changed.is_empty() {
        return None;
    }
    let swept = beyond.iter().filter(|cell| cell["status"] != "failed").count();
    Some(format!(
        "changed on {} of the {swept} changes sampled outside its relevance hints ({}): they miss files it reads, so it changes more often than this says. Add them to its definition's `relevance`",
        changed.len(),
        changed.join(", ")
    ))
}
