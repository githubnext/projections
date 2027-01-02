//! `POST /api/adopt`: adopting explore candidates.

use std::{
    sync::Arc,
    time::{Duration, Instant},
};

use anyhow::Result;
use axum::http::StatusCode;
use serde_json::Value;

use crate::{
    runtime::Runner,
    service::{http::HttpError, state::ServiceState},
};

/// `POST /api/adopt`: previews, and writes in an explore session or a repository's
/// service, which runs projections' code.
pub(in crate::service) async fn write(state: &Arc<ServiceState>, body: &Value) -> Result<Value, HttpError> {
    let dry_run = body["dryRun"].as_bool().unwrap_or(false);
    if !dry_run && state.explore.is_none() && !state.trust {
        return Err(HttpError::new(
            StatusCode::FORBIDDEN,
            "Writing repository files needs an explore session (a repository with no projections yet), as this server writes none otherwise",
        ));
    }
    let expected = body["digest"].as_str().map(str::to_owned);
    if !dry_run && expected.is_none() {
        return Err(invalid("digest is required to write: preview with dryRun first"));
    }
    let runner = state.runner();
    let task = adopt(state, runner, body, expected, dry_run)?;
    let result = task
        .await
        .map_err(|_| HttpError::new(StatusCode::INTERNAL_SERVER_ERROR, "Writing failed"))?;
    result.map_err(|error| {
        let status = if crate::onboard::is_conflict(&error) {
            StatusCode::CONFLICT
        } else {
            StatusCode::BAD_REQUEST
        };
        HttpError::new(status, format!("{error:#}"))
    })
}

/// Time kept from a request's deadline for adopting to write its files.
const WRITING_TIME: Duration = Duration::from_secs(5);
/// Time kept from drawing for what follows it: the candidates' definitions and bookmarks.
const DRAWING_MARGIN: Duration = Duration::from_secs(5);

fn invalid(message: &str) -> HttpError {
    HttpError::new(StatusCode::BAD_REQUEST, message)
}

/// Adopting the candidates `body` names, bookmarking the latest sweep's
/// most-changed cells.
fn adopt(
    state: &Arc<ServiceState>,
    runner: Runner,
    body: &Value,
    expected: Option<String>,
    dry_run: bool,
) -> Result<tokio::task::JoinHandle<Result<Value>>, HttpError> {
    let ids: Vec<String> = body["projections"]
        .as_array()
        .filter(|ids| !ids.is_empty() && ids.len() <= 50)
        .and_then(|ids| ids.iter().map(|id| id.as_str().map(str::to_owned)).collect())
        .ok_or_else(|| invalid("projections must name 1-50 candidates"))?;
    let count = match &body["bookmarks"] {
        Value::Null => 3,
        value => value
            .as_u64()
            .filter(|count| *count <= 20)
            .ok_or_else(|| invalid("bookmarks must be 0-20"))? as usize,
    };
    // A candidate the latest sweep found blocked (every extraction failed) can't run here as proposed: it isn't adopted.
    let (blocked, notes, ids) = {
        let sweep = state.sweep.lock().unwrap_or_else(|error| error.into_inner());
        // Only a finished sweep's: a running or stopped one's cells are partial, its later ones perhaps successes.
        let finished = sweep.as_ref().filter(|sweep| sweep.status.is_completed());
        let blocked = finished
            .map(|sweep| crate::sweep::blocked::of(&ids, &sweep.cells))
            .unwrap_or_default();
        // Each said with its row, for the needs explore reported for it.
        let notes: Vec<String> = blocked
            .iter()
            .map(|(id, error)| {
                let row = finished.and_then(|sweep| sweep.rows.iter().find(|row| row["projection"] == id.as_str()));
                crate::sweep::blocked::not_adopted(id, error, crate::sweep::blocked::Swept::Kept, row)
            })
            .collect();
        let adopted: Vec<String> = ids
            .into_iter()
            .filter(|id| !blocked.iter().any(|(blocked, _)| blocked == id))
            .collect();
        (blocked, notes, adopted)
    };
    if ids.is_empty() {
        return Err(invalid(&format!("Nothing was adopted: {}", notes.join("; "))));
    }
    // Bookmarks come from the latest sweep's most-changed cells, passing over those too large to read.
    let swept = {
        let sweep = state.sweep.lock().unwrap_or_else(|error| error.into_inner());
        sweep.as_ref().filter(|_| count > 0).map(|sweep| {
            let cells: Vec<Value> = sweep
                .cells
                .iter()
                .filter(|cell| ids.iter().any(|id| cell["projection"] == id.as_str()))
                .cloned()
                .collect();
            (sweep.id.clone(), sweep.swept.clone(), cells)
        })
    };
    // The request is answered `408` at its deadline; drawing stops in time to write before it, and nothing is written
    // after it.
    let deadline = Instant::now() + crate::service::routes::REQUEST_TIMEOUT - WRITING_TIME;
    let drawing = crate::onboard::drawing::Drawing::with(
        &state.repo,
        state.trust,
        state.assets.clone(),
        state.browsers.clone(),
        state.rendering_cancel.clone(),
    )
    .within(state.rendering.clone(), deadline - DRAWING_MARGIN);
    let sweeps = state.clone();
    Ok(tokio::task::spawn_blocking(move || {
        let found: Vec<crate::onboard::bookmarks::Highlights> = match &swept {
            Some((sweep_id, changes, cells)) => ids
                .iter()
                .map(|id| {
                    // The Inspector's sweep keeps every changed cell's comparison for its thumbnails; one is looked up
                    // only when its turn to be drawn comes, so the request holds one at a time. A cell without one, or
                    // whose sweep another has replaced, is judged by its changed items rather than extracted again.
                    let mut draw = |cell: &Value| {
                        let comparison = |_: &crate::sweep::Change| {
                            let sweep = sweeps.sweep.lock().unwrap_or_else(|error| error.into_inner());
                            let sweep = sweep.as_ref().filter(|sweep| &sweep.id == sweep_id)?;
                            sweep.comparisons.get(&crate::sweep::cell_key(cell)).cloned()
                        };
                        crate::onboard::drawing::on_demand(cell, changes, comparison, |comparison| drawing.measure(id, comparison))
                    };
                    crate::onboard::bookmarks::highlights(id, changes, cells, count, &mut draw)
                })
                .collect(),
            None => Vec::new(),
        };
        let highlights: Vec<_> = found.iter().flat_map(|found| found.found.clone()).collect();
        let skipped: Vec<Value> = found
            .iter()
            .flat_map(|found| found.skipped.iter().map(crate::onboard::bookmarks::Skipped::json))
            .collect();
        let root = runner.repository_root()?;
        let candidates = crate::explore::adoptable(&runner, &root, &ids)?;
        anyhow::ensure!(
            dry_run || Instant::now() < deadline,
            "Adopting took longer than the request allows, so nothing was written: preview it again"
        );
        let mut result = crate::onboard::adopt(&root, &candidates, &ids, &highlights, expected.as_deref(), dry_run)?;
        result["skipped"] = Value::Array(skipped);
        result["blocked"] = blocked
            .iter()
            .map(|(id, error)| serde_json::json!({"projection": id, "error": error}))
            .collect();
        Ok(result)
    }))
}
