//! `sweep`: projections run over recent changes, summarized per projection.

use std::fmt::Write as _;

use serde_json::{Value, json};

use super::super::{Answer, Failure, OnDrop, Outcome, POLL, get, plural, post, text};
use crate::{
    service::Service,
    sweep::{self, signal},
};

/// A swept change in words: `#12 Add posts`, else its short commit and title.
fn change_label(change: &Value) -> String {
    let title = text(&change["title"]);
    match change["number"].as_u64() {
        Some(number) if title.contains(&format!("#{number}")) => title.to_owned(),
        Some(number) => format!("#{number} {title}"),
        None => format!("{} {}", &text(&change["after"])[..text(&change["after"]).len().min(8)], title),
    }
}

pub(in crate::tools) async fn sweep(service: &Service, input: &Value) -> Answer {
    let started = if input["latest"] == true {
        None
    } else {
        let mut body = json!({});
        for key in ["projections", "last"] {
            if !input[key].is_null() {
                body[key] = input[key].clone();
            }
        }
        let created = post(service, "/api/sweep", &body).await?;
        Some(text(&created["id"]).to_owned())
    };
    let mut cancel = OnDrop(started.clone().map(|id| move || service.cancel_sweep(&id)));
    let sweep = loop {
        let body = get(service, "/api/sweep").await?;
        let sweep = body["sweep"].clone();
        if sweep.is_null() {
            return Err(Failure::from("No sweep has run yet: call sweep without latest"));
        }
        if started.as_deref().is_some_and(|id| sweep["id"] != id) {
            cancel.disarm();
            return Err(Failure::from(
                "Another sweep (from the Explore view or another call) replaced this one; call sweep with latest to summarize it",
            ));
        }
        if sweep["status"] != "running" || started.is_none() {
            break sweep;
        }
        tokio::time::sleep(POLL).await;
    };
    cancel.disarm();
    match text(&sweep["status"]) {
        "failed" => {
            return Err(Failure(format!("The sweep failed: {}", text(&sweep["error"]))));
        }
        "cancelled" => return Err(Failure::from("The sweep was cancelled")),
        _ => {}
    }
    Ok(summarize_sweep(&sweep))
}

/// A sweep per projection: changed in N of M, the median size, and the changes it showed most on.
pub(in crate::tools) fn summarize_sweep(sweep: &Value) -> Outcome {
    let changes: Vec<&Value> = sweep["changes"].as_array().into_iter().flatten().collect();
    let rows: Vec<&Value> = sweep["projections"].as_array().into_iter().flatten().collect();
    let cells: Vec<&Value> = sweep["cells"].as_array().into_iter().flatten().collect();
    let total = changes.len();
    let mut out = String::new();
    let _ = writeln!(
        out,
        "Swept {} with {}{}:",
        plural(total, "recent change", "recent changes"),
        plural(rows.len(), "projection", "projections"),
        if sweep["status"] == "running" {
            " (still running: partial)"
        } else {
            ""
        }
    );
    let bots = changes.iter().filter(|change| change["bot"] == true).count();
    if let Some(note) = crate::sweep::bots::note(bots, total) {
        let _ = writeln!(out, "{note}.");
    }
    let mut projections = Vec::new();
    let ranked = signal::ranked(
        rows.iter().copied(),
        &cells,
        sweep["window"].as_u64().and_then(|window| usize::try_from(window).ok()),
    );
    for (row, tally) in &ranked {
        let id = text(&row["projection"]);
        let Some(tally) = tally else {
            let outcome = row["status"]
                .as_str()
                .filter(|status| matches!(*status, "failed" | sweep::blocked::STATUS))
                .unwrap_or("skipped");
            let _ = writeln!(out, "- {id}: {outcome}. {}", text(&row["error"]));
            let mut projection = json!({"projection": id, "status": row["status"], "error": row["error"]});
            if sweep::needs::left_out(row) {
                projection["needs"] = row["needs"].clone();
            }
            if let Some(signal) = signal::of_row(row, None) {
                projection["signal"] = json!(signal.name());
            }
            projections.push(projection);
            continue;
        };
        let (mut line, mut projection) = summarize_projection(id, tally, &changes, &cells);
        // Its failures, beside what explore reported it needs, which may be why.
        if let Some(needs) = sweep::needs::failed_text(row).filter(|_| tally.failed > 0) {
            let _ = write!(line, "; {needs}");
            projection["needs"] = row["needs"].clone();
        }
        let _ = writeln!(out, "{line}");
        projections.push(projection);
    }
    let advice = signal::advice(&ranked);
    out.push_str(&advice);
    // Candidates the sweep left out, as `explore --sweep` lists them: sweep one by naming it.
    let not_swept: Vec<String> = sweep["notSwept"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|row| format!("{} ({} touched)", text(&row["projection"]), row["touched"]))
        .collect();
    if !not_swept.is_empty() {
        let _ = writeln!(
            out,
            "Not swept (of each extractor's per-project candidates, it tried those recent changes touched most; name one to sweep it): {}.",
            not_swept.join(", ")
        );
    }
    let busiest = busiest(&changes, &cells);
    if !busiest.is_empty() {
        let names: Vec<String> = busiest
            .iter()
            .map(|(count, change)| format!("{} ({count} projections)", change_label(change)))
            .collect();
        let _ = writeln!(out, "Changes where several projections changed: {}.", names.join(", "));
    }
    let busiest: Vec<Value> = busiest
        .iter()
        .map(|(count, change)| json!({"before": change["before"], "after": change["after"], "label": change_label(change), "projections": count}))
        .collect();
    Outcome::new(
        out,
        json!({"id": sweep["id"], "status": sweep["status"], "changes": total, "botChanges": bots, "projections": projections, "notSwept": sweep["notSwept"], "busiest": busiest}),
    )
}

/// A ready projection's line and structured summary: how many of the swept
/// changes it changed on, their median size and the ones it changed most on.
fn summarize_projection(id: &str, tally: &signal::Tally, changes: &[&Value], cells: &[&Value]) -> (String, Value) {
    let total = changes.len();
    let mine: Vec<&&Value> = cells.iter().filter(|cell| cell["projection"] == id).collect();
    let mut changed: Vec<&&Value> = mine
        .iter()
        .copied()
        .filter(|cell| cell["status"] == "changed" && !sweep::presence::outside(cell))
        .collect();
    let failed: Vec<&&Value> = mine.iter().copied().filter(|cell| cell["status"] == "failed").collect();
    let mut sizes: Vec<u64> = changed.iter().filter_map(|cell| cell["changes"].as_u64()).collect();
    sizes.sort_unstable();
    let median = (!sizes.is_empty()).then(|| sizes[sizes.len() / 2]);
    changed.sort_by_key(|cell| std::cmp::Reverse(cell["changes"].as_u64().unwrap_or(0)));
    let top: Vec<Value> = changed
        .iter()
        .take(3)
        .map(|cell| {
            json!({"before": cell["before"], "after": cell["after"], "label": label_of(changes, &cell["after"]),
                "changes": cell["changes"], "steps": cell["steps"], "counts": cell["counts"]})
        })
        .collect();
    let mut line = format!("- {id}: ");
    // A candidate whose every extraction failed can't run here: blocked, with its first error, never a signal.
    if tally.signal == signal::Signal::Blocked {
        let error = sweep::blocked::first_error(id, cells.iter().copied()).unwrap_or_default();
        let _ = write!(line, "{}: {error}", sweep::blocked::STATUS);
        if let Some(note) = signal::note(tally) {
            let _ = write!(line, "; {note}");
        }
        let projection = json!({"projection": id, "status": sweep::blocked::STATUS, "changed": 0, "of": total,
            "failed": failed.len(), "error": error});
        return (line, projection);
    }
    // Failures first, with their count, so a projection that failed is never read as one that showed nothing.
    if let Some(first) = failed.first() {
        if tally.signal != signal::Signal::Failed {
            line.push_str("partial, ");
        }
        // Why, as the sweep words it: the extractor's own report, else the line of stderr that names the error.
        let _ = write!(line, "{} (first: {})", tally.failed_text(), sweep::failure_reason(first));
        if tally.signal != signal::Signal::Failed {
            let _ = write!(line, "; changed in {} of the {} it ran on", changed.len(), tally.judged);
        }
    } else {
        let _ = write!(line, "changed in {} of {total}", changed.len());
    }
    if let Some(median) = median {
        let _ = write!(line, " (median {})", plural(median as usize, "change", "changes"));
    }
    if !top.is_empty() {
        let most: Vec<String> = top
            .iter()
            .map(|item| format!("{} ({})", text(&item["label"]), sweep::counts::text(&item["counts"])))
            .collect();
        let _ = write!(line, "; most on {}", most.join(", "));
    }
    if let Some(presence) = presence_text(changes, &mine) {
        let _ = write!(line, "; what it describes was {presence}");
    }
    if let Some(note) = signal::note(tally) {
        let _ = write!(line, "; {note}");
    }
    let mut projection = json!({"projection": id, "status": "ready", "changed": changed.len(), "of": total,
        "failed": failed.len(), "median": median, "top": top, "signal": tally.signal.name()});
    sweep::presence::annotate(&mut projection, tally);
    if let Some(stderr) = failed.first().map(|cell| &cell["stderr"]).filter(|stderr| stderr.is_string()) {
        projection["firstFailure"] = json!({"error": failed[0]["error"], "stderr": stderr});
    }
    (line, projection)
}

/// The changes that added or removed what a projection describes, by label, and how many lacked it on both sides:
/// `added on #12, absent on 9`. None when every change had it on both sides.
fn presence_text(changes: &[&Value], mine: &[&&Value]) -> Option<String> {
    let on = |presence: &str| -> Vec<String> {
        changes
            .iter()
            .filter(|change| {
                mine.iter()
                    .any(|cell| cell["after"] == change["after"] && cell["presence"] == presence)
            })
            .map(|change| change_label(change))
            .collect()
    };
    let mut parts: Vec<String> = ["added", "removed"]
        .into_iter()
        .filter_map(|presence| {
            let labels = on(presence);
            (!labels.is_empty()).then(|| format!("{presence} on {}", labels.join(", ")))
        })
        .collect();
    let absent = on("absent").len();
    if absent > 0 {
        parts.push(format!("absent on {absent}"));
    }
    (!parts.is_empty()).then(|| parts.join(", "))
}

/// A swept change's label by its after revision, else its short commit.
fn label_of(changes: &[&Value], after: &Value) -> String {
    changes
        .iter()
        .find(|change| change["after"] == *after)
        .map(|change| change_label(change))
        .unwrap_or_else(|| text(after).chars().take(8).collect())
}

/// The changes where several projections changed: the best ones to look at.
fn busiest<'a>(changes: &[&'a Value], cells: &[&Value]) -> Vec<(usize, &'a Value)> {
    let mut busiest: Vec<(usize, &Value)> = changes
        .iter()
        .map(|change| {
            let count = cells
                .iter()
                .filter(|cell| cell["after"] == change["after"] && cell["status"] == "changed" && !sweep::presence::outside(cell))
                .count();
            (count, *change)
        })
        .filter(|(count, _)| *count > 1)
        .collect();
    busiest.sort_by_key(|(count, _)| std::cmp::Reverse(*count));
    busiest.truncate(3);
    busiest
}
