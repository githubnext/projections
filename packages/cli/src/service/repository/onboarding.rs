//! `POST /api/adopt`: adopting explore candidates.

use std::{
    collections::HashMap,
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

/// `POST /api/adopt`: previews, and writes in an explore session or a runner
/// started with `--trust`.
pub(in crate::service) async fn write(state: &Arc<ServiceState>, body: &Value) -> Result<Value, HttpError> {
    let dry_run = body["dryRun"].as_bool().unwrap_or(false);
    if !dry_run && state.explore.is_none() && !state.trust {
        return Err(HttpError::new(
            StatusCode::FORBIDDEN,
            "Writing repository files needs an explore session (a repository with no projections yet) or --trust (in VS Code, a trusted workspace)",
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
    // Bookmarks come from the latest sweep's most-changed cells, passing over those too large to read, and the
    // comparisons of those worth drawing to measure what their pictures draw.
    let swept = {
        let sweep = state.sweep.lock().unwrap_or_else(|error| error.into_inner());
        sweep.as_ref().filter(|_| count > 0).map(|sweep| {
            let cells: Vec<Value> = sweep
                .cells
                .iter()
                .filter(|cell| ids.iter().any(|id| cell["projection"] == id.as_str()))
                .cloned()
                .collect();
            let comparisons: HashMap<String, Arc<Value>> = cells
                .iter()
                .filter(|cell| crate::onboard::legibility::worth_drawing(cell))
                .filter_map(|cell| {
                    let key = crate::sweep::cell_key(cell);
                    Some((key.clone(), sweep.comparisons.get(&key)?.clone()))
                })
                .collect();
            (sweep.swept.clone(), cells, comparisons)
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
    Ok(tokio::task::spawn_blocking(move || {
        let found: Vec<crate::onboard::bookmarks::Highlights> = match &swept {
            Some((changes, cells, comparisons)) => ids
                .iter()
                .map(|id| {
                    // The Inspector's sweeps keep every changed cell's comparison; one without is judged by its changed
                    // items rather than extracted again within the request.
                    let mut draw = |cell: &Value| {
                        comparisons
                            .get(&crate::sweep::cell_key(cell))
                            .map_or(crate::onboard::legibility::Measure::Unmeasured, |comparison| {
                                drawing.measure(id, comparison)
                            })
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
        Ok(result)
    }))
}
