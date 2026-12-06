//! The renderer checks every renderer is held to, run by the Inspector's
//! stage in the real host frame of a headless browser.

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

/// How long the renderer checks may take: `--timeout` when `given`, else each scenario's own default
/// ([`checks_timeout`]), from the loaded `scenarios` (their keys and subjects).
pub(super) struct Timeouts<'a> {
    pub given: Option<Duration>,
    pub scenarios: &'a Value,
}

impl Timeouts<'_> {
    /// The time scenario `key` may take.
    fn of(&self, key: &str) -> Duration {
        self.given.unwrap_or_else(|| {
            let scenario = self
                .scenarios
                .as_array()
                .into_iter()
                .flatten()
                .find(|scenario| scenario["key"] == key);
            checks_timeout(scenario.map_or(&Value::Null, |scenario| &scenario["subject"]))
        })
    }
}

/// The checks' own time on a scenario of no unusual size, which also bounds opening the stage.
pub(super) const CHECKS_TIMEOUT: Duration = Duration::from_secs(120);

/// The default time the renderer checks may take on a scenario `subject` (`{mode, extraction}` or `{mode, before,
/// after}`): two minutes, and a second more for every ten entities its larger revision holds beyond a thousand, at most
/// fifteen minutes. Every check reads every part of the document drawn, so a large schema takes longer, most of all on a
/// runner of few cores.
pub(super) fn checks_timeout(subject: &Value) -> Duration {
    let count = |extraction: &Value| {
        extraction["entities"]
            .as_array()
            .or_else(|| extraction["extraction"]["entities"].as_array())
            .map_or(0, Vec::len) as u64
    };
    let entities = [&subject["extraction"], &subject["before"], &subject["after"]]
        .into_iter()
        .map(count)
        .max()
        .unwrap_or(0);
    (CHECKS_TIMEOUT + Duration::from_secs(entities.saturating_sub(1_000) / 10)).min(Duration::from_secs(900))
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
    timeouts: Timeouts<'_>,
    cancel: Arc<AtomicBool>,
) -> Result<Vec<(String, Value)>> {
    let timeout = timeouts.given.unwrap_or(CHECKS_TIMEOUT);
    let budgets: Vec<Duration> = keys.iter().map(|key| timeouts.of(key)).collect();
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
    let results = tokio::task::spawn_blocking(move || -> Result<Vec<(String, Value)>> {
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
        // time (`budgets`, one per key).
        let deadline = Instant::now() + timeout;
        let page = browser.open_page(deadline)?;
        let results = served
            .attach(&mut browser, &page.session, handle, deadline)
            .and_then(|()| run_stage(&mut browser, &page.session, &url, (keys, &options), &budgets, deadline));
        browsers.give(browser, page)?;
        results
    })
    .await;
    host.close().await;
    let results = results.context("The renderer checks task failed")??;
    Ok(results)
}

/// Opens the stage at `url` on `session` and runs the checks of every scenario in `keys`.
fn run_stage(
    browser: &mut browser::Browser,
    session: &str,
    url: &str,
    (keys, options): (Vec<String>, &Value),
    budgets: &[Duration],
    deadline: Instant,
) -> Result<Vec<(String, Value)>> {
    let navigated = browser.call("Page.navigate", json!({"url": url}), Some(session), deadline)?;
    if let Some(error) = navigated["errorText"].as_str() {
        bail!("The browser could not open the Inspector: {error}");
    }
    wait_for_stage(browser, session, deadline)?;
    let mut results = Vec::new();
    for (key, timeout) in keys.into_iter().zip(budgets.iter().copied()) {
        let deadline = Instant::now() + timeout;
        let value = evaluate(
            browser,
            session,
            deadline,
            &format!(
                "window.projectionsStage.runChecks({}, {}).then(results => JSON.stringify(results))",
                serde_json::to_string(&key)?,
                options
            ),
        )
        .map_err(|error| {
            if Instant::now() >= deadline {
                anyhow::anyhow!(
                    "The renderer checks on scenario {key} did not finish within {} s (--timeout); raise --timeout, or check a smaller extraction with --from",
                    timeout.as_secs()
                )
            } else {
                error
            }
        })?;
        let checks: Value = serde_json::from_str(value.as_str().unwrap_or("[]"))?;
        results.push((key, checks));
    }
    Ok(results)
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

#[cfg(test)]
mod tests {
    use super::*;

    /// An extraction of `count` entities.
    fn extraction(count: usize) -> Value {
        json!({"entities": (0..count).map(|index| json!({"id": format!("e{index}")})).collect::<Vec<_>>()})
    }

    #[test]
    fn a_larger_scenario_gets_longer_by_default() {
        let alone = |count| checks_timeout(&json!({"mode": "extraction", "extraction": extraction(count)}));
        assert_eq!(alone(0), CHECKS_TIMEOUT);
        assert_eq!(alone(1_000), CHECKS_TIMEOUT);
        // A schema of some 120 tables: its larger revision counts, and an extraction document's entities as a raw one's.
        let compared = json!({"mode": "comparison", "before": extraction(2_146), "after": {"extraction": extraction(2_165)}});
        assert_eq!(checks_timeout(&compared), Duration::from_secs(120 + 116));
        assert_eq!(alone(100_000), Duration::from_secs(900));
        // --timeout applies as given, and a scenario not found gets the checks' own time.
        let scenarios = json!([{"key": "check/head", "subject": compared}]);
        let given = Timeouts {
            given: Some(Duration::from_secs(30)),
            scenarios: &scenarios,
        };
        assert_eq!(given.of("check/head"), Duration::from_secs(30));
        let scaled = Timeouts {
            given: None,
            scenarios: &scenarios,
        };
        assert_eq!(scaled.of("check/head"), Duration::from_secs(236));
        assert_eq!(scaled.of("check/other"), CHECKS_TIMEOUT);
    }
}
