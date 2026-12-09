//! The renderer checks every renderer is held to, run by the Inspector's
//! stage in the real host frame of a headless browser.

use super::budget::{Budget, RanOut};
use super::constants::{CHECKS_TIMEOUT, PROGRESS_POLL, PROGRESS_RESPONSE};
use crate::{
    assets, browser,
    headless::{self, Host},
    service::{FixturesOptions, InspectorOptions},
};
use anyhow::{Context, Result, bail, ensure};
use serde_json::{Value, json};
use std::{
    path::{Path, PathBuf},
    sync::{Arc, atomic::AtomicBool},
    thread,
    time::{Duration, Instant},
};

/// The scenarios the renderer checks run: their documents, the projection's renderer bundle if it has one, whether that
/// bundle may run (`--trust`), and the keys of the scenarios to check.
pub(super) struct Scenarios<'a> {
    pub sources: &'a [PathBuf],
    pub bundle: Option<PathBuf>,
    pub trust: bool,
    pub keys: &'a [String],
    /// The checks to run, by ID; empty for every one.
    pub checks: &'a [String],
}

/// One scenario's renderer check results, and whether its budget ran out before they finished ([`RanOut`]).
pub(super) struct ScenarioChecks {
    pub key: String,
    /// The finished checks' results, as the stage reports them.
    pub checks: Value,
    pub ran_out: Option<RanOut>,
}

/// Runs the host's renderer checks on `scenarios` in a headless browser.
pub(super) async fn renderer_checks(
    Scenarios {
        sources: scenarios,
        bundle,
        trust,
        keys,
        checks,
    }: Scenarios<'_>,
    (executable, sandbox): (&Path, browser::Sandbox),
    browsers: &browser::Pool,
    given: Option<Duration>,
    cancel: Arc<AtomicBool>,
) -> Result<Vec<ScenarioChecks>> {
    let timeout = given.unwrap_or(CHECKS_TIMEOUT);
    let budget = Budget::new(given);
    let client = assets::inspector_assets()?;
    let host = Arc::new(
        Host::new(InspectorOptions {
            repo: std::env::current_dir()?,
            trust: false,
            document: None,
            custom_renderers: false,
            renderer_bundle: None,
            assets: client.path.clone(),
            fixtures: Some(FixturesOptions {
                sources: scenarios.to_vec(),
                renderers: bundle.into_iter().collect(),
                trust,
            }),
            executable: None,
            explore: None,
            candidates: Vec::new(),
            execution: Default::default(),
        })
        .await?,
    );
    let url = format!("{}/?view=stage", headless::ORIGIN);
    let (served, handle) = (host.clone(), tokio::runtime::Handle::current());
    let executable = executable.to_path_buf();
    let keys = keys.to_vec();
    let options = if checks.is_empty() { json!({}) } else { json!({"checks": checks}) };
    let browsers = browsers.clone();
    let results = tokio::task::spawn_blocking(move || -> Result<Vec<ScenarioChecks>> {
        let mut browser = browsers.take(browser::LaunchOptions {
            executable: &executable,
            transport: browser::Transport::default(),
            sandbox,
            width: 1280,
            height: 800,
            scale: 1.0,
            startup: timeout,
            cancel,
        })?;
        // Opening the stage has its own budget, from after any wait for a launch slot; each scenario then gets its own
        // time ([`Budget`]).
        let deadline = Instant::now() + timeout;
        let page = browser.open_page(deadline)?;
        let results = served
            .attach(&mut browser, &page.session, handle, deadline)
            .and_then(|()| run_stage(&mut browser, &page.session, &url, (keys, &options), budget, deadline));
        browsers.give(browser, page)?;
        results
    })
    .await;
    host.close().await;
    let results = results.context("The renderer checks task failed")??;
    Ok(results)
}

/// Opens the stage at `url` on `session` and runs the checks of every scenario in `keys`, each held to its `budget`.
/// A scenario whose budget runs out keeps the checks that finished, and the stage is opened again for the next.
fn run_stage(
    browser: &mut browser::Browser,
    session: &str,
    url: &str,
    (keys, options): (Vec<String>, &Value),
    budget: Budget,
    deadline: Instant,
) -> Result<Vec<ScenarioChecks>> {
    open_stage(browser, session, url, deadline)?;
    let mut results = Vec::new();
    for key in keys {
        let checked = run_scenario(browser, session, &key, options, budget)?;
        if checked.ran_out.is_some() {
            // Its last check still runs in the page: a fresh stage for the next scenario.
            open_stage(browser, session, url, Instant::now() + CHECKS_TIMEOUT)?;
        }
        results.push(checked);
    }
    Ok(results)
}

/// Opens (or opens again) the stage at `url` on `session`, and waits until it is ready.
fn open_stage(browser: &mut browser::Browser, session: &str, url: &str, deadline: Instant) -> Result<()> {
    let navigated = browser.call("Page.navigate", json!({"url": url}), Some(session), deadline)?;
    if let Some(error) = navigated["errorText"].as_str() {
        bail!("The browser could not open the Inspector: {error}");
    }
    wait_for_stage(browser, session, deadline)
}

/// Runs scenario `key`'s checks, reading their progress (`window.projectionsStage.checkProgress()`) until they finish
/// or the `budget`, measured from their first render once it has finished, runs out.
fn run_scenario(browser: &mut browser::Browser, session: &str, key: &str, options: &Value, budget: Budget) -> Result<ScenarioChecks> {
    let started = Instant::now();
    evaluate(
        browser,
        session,
        started + CHECKS_TIMEOUT,
        &format!("window.projectionsStage.startChecks({}, {})", serde_json::to_string(key)?, options),
    )?;
    let mut last = json!({"finished": []});
    loop {
        thread::sleep(PROGRESS_POLL);
        // A page too busy to answer is still running its checks; the last progress read stands.
        if let Ok(read) = evaluate(
            browser,
            session,
            Instant::now() + PROGRESS_RESPONSE,
            "JSON.stringify(window.projectionsStage.checkProgress())",
        ) {
            last = serde_json::from_str(read.as_str().unwrap_or("{}"))?;
        }
        if last["done"] == true {
            if let Some(error) = last["error"].as_str() {
                bail!("{error}");
            }
            return Ok(ScenarioChecks {
                key: key.to_owned(),
                checks: last["finished"].clone(),
                ran_out: None,
            });
        }
        let first_render = last["firstRenderMs"].as_u64().map(Duration::from_millis);
        if started.elapsed() >= budget.limit(first_render) {
            let running = last["running"].as_object().map(|running| {
                (
                    running["id"].as_str().unwrap_or_default().to_owned(),
                    running["title"].as_str().unwrap_or_default().to_owned(),
                    Duration::from_millis(running["elapsedMs"].as_u64().unwrap_or(0)),
                )
            });
            return Ok(ScenarioChecks {
                key: key.to_owned(),
                checks: last["finished"].clone(),
                ran_out: Some(RanOut {
                    budget,
                    first_render,
                    running,
                }),
            });
        }
    }
}

fn evaluate(browser: &mut browser::Browser, session: &str, deadline: Instant, expression: &str) -> Result<Value> {
    let result = browser.call(
        "Runtime.evaluate",
        json!({"expression": expression, "awaitPromise": true, "returnByValue": true}),
        Some(session),
        deadline,
    )?;
    if let Some(exception) = result.get("exceptionDetails") {
        bail!(
            "{}",
            exception["exception"]["description"]
                .as_str()
                .or(exception["text"].as_str())
                .unwrap_or("The page threw")
        );
    }
    Ok(result["result"]["value"].clone())
}

/// Waits until the Inspector's stage reports it is ready.
fn wait_for_stage(browser: &mut browser::Browser, session: &str, deadline: Instant) -> Result<()> {
    loop {
        ensure!(Instant::now() < deadline, "The Inspector's stage did not start in time");
        let state = evaluate(
            browser,
            session,
            deadline,
            // Polled while the navigation replaces about:blank, when there may be no document element yet.
            "document.documentElement?.dataset.projectionsStage ?? ''",
        )?;
        match state.as_str() {
            Some("ready") => return Ok(()),
            Some("failed") => bail!(
                "{}",
                evaluate(browser, session, deadline, "document.body.innerText")?
                    .as_str()
                    .unwrap_or("The stage failed")
            ),
            _ => thread::sleep(Duration::from_millis(100)),
        }
    }
}
