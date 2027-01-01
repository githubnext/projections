//! The renderer checks every renderer is held to, run by the Inspector's
//! stage in the real host frame of a headless browser.

use super::budget::{Budget, Measured, RanOut};
use super::constants::{CHECK_PAGES, CHECKS_TIMEOUT, FINAL_READ, PROGRESS_POLL, PROGRESS_RESPONSE};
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

/// The renderer checks' results: each scenario's that ran, and, when one could not run (or the stage could not be
/// opened again after a scenario ran out), why the rest weren't, the results so far kept.
pub(super) struct Checked {
    pub scenarios: Vec<ScenarioChecks>,
    pub stopped: Option<anyhow::Error>,
}

/// One scenario's renderer check results, and whether its budget ran out before they finished ([`RanOut`]).
pub(super) struct ScenarioChecks {
    pub key: String,
    /// The finished checks' results, as the stage reports them.
    pub checks: Value,
    pub ran_out: Option<RanOut>,
    /// Its pages' renderer process crashed, so its checks ran again in fresh pages ([`run_stage`]).
    pub retried: bool,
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
) -> Result<Checked> {
    let timeout = given.unwrap_or(CHECKS_TIMEOUT);
    let budget = Budget::new(given);
    // Without a bundle of its own the projection's renderer is a built-in: the checks of a renderer's own craft
    // (`code-font`) are its harness's to run, not a note the definition can act on.
    let built_in = bundle.is_none();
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
    let mut options = if checks.is_empty() { json!({}) } else { json!({"checks": checks}) };
    if built_in {
        options["builtInRenderer"] = json!(true);
    }
    let browsers = browsers.clone();
    let pages = check_pages(checks.len());
    let results = tokio::task::spawn_blocking(move || -> Result<Checked> {
        let mut browser = browsers.take(browser::LaunchOptions {
            executable: &executable,
            transport: browser::Transport::default(),
            sandbox,
            locale: None,
            width: 1280,
            height: 800,
            scale: 1.0,
            startup: timeout,
            cancel,
        })?;
        // Opening the stage has its own budget, from after any wait for a launch slot; each scenario then gets its own
        // time ([`Budget`]).
        let deadline = Instant::now() + timeout;
        let mut stages = Stages {
            host: &served,
            handle,
            url: &url,
            pages: Vec::new(),
        };
        let results = stages
            .fill(&mut browser, pages, deadline)
            .and_then(|()| run_stage(&mut browser, &mut stages, (keys, &options), budget));
        // The browser goes back to the pool with one of its pages, which closes it; a browser left with none is closed.
        let mut opened = stages.pages.into_iter();
        let first = opened.next();
        for page in opened {
            let _ = browser.close_page(page);
        }
        match first {
            Some(page) => browsers.give(browser, page)?,
            None => browser.close()?,
        }
        results
    })
    .await;
    host.close().await;
    let results = results.context("The renderer checks task failed")??;
    Ok(results)
}

/// How many pages a scenario's renderer checks run in at once: [`CHECK_PAGES`], no more than the machine's processors
/// or the `checks` asked for (none for every check), unless `PROJECTIONS_CHECK_PAGES` says how many.
fn check_pages(checks: usize) -> usize {
    let wanted = std::env::var("PROJECTIONS_CHECK_PAGES")
        .ok()
        .and_then(|value| value.parse::<usize>().ok())
        .filter(|pages| *pages > 0)
        .unwrap_or_else(|| thread::available_parallelism().map_or(1, usize::from).min(CHECK_PAGES));
    if checks == 0 { wanted } else { wanted.min(checks) }
}

/// The pages a check run's stages are open in, each in a browser context, and so a renderer process, of its own.
struct Stages<'a> {
    host: &'a Host,
    handle: tokio::runtime::Handle,
    url: &'a str,
    pages: Vec<browser::Page>,
}

impl Stages<'_> {
    /// Opens pages until there are `count`, each with the stage open.
    fn fill(&mut self, browser: &mut browser::Browser, count: usize, deadline: Instant) -> Result<()> {
        while self.pages.len() < count {
            let page = browser.open_page(deadline)?;
            let session = page.session.clone();
            self.pages.push(page);
            self.host.attach(browser, &session, self.handle.clone(), deadline)?;
            open_stage(browser, &session, self.url, deadline)?;
        }
        Ok(())
    }

    /// Closes every page and opens as many again: new browser contexts, so new renderer processes, which keep nothing
    /// of the scenarios before (a renderer process that checked large documents can run out of memory laying out
    /// another, githubnext/projections#1474).
    fn renew(&mut self, browser: &mut browser::Browser, deadline: Instant) -> Result<()> {
        let count = self.pages.len();
        for page in self.pages.drain(..) {
            let _ = browser.close_page(page);
        }
        self.fill(browser, count, deadline)
    }

    fn sessions(&self) -> Vec<&str> {
        self.pages.iter().map(|page| page.session.as_str()).collect()
    }

    /// Whether a page's renderer process crashed ([`Host::crashed`]).
    fn crashed(&self) -> bool {
        self.pages.iter().any(|page| self.host.crashed(&page.session))
    }
}

/// Runs the checks of every scenario in `keys` across the open `stages`, each held to its `budget`, in fresh stages
/// ([`Stages::renew`]): a scenario keeps none of the memory the ones before it used, which costs a few percent of a
/// run. A scenario whose pages' renderer process crashed runs once more in fresh pages, as the crash says nothing about
/// the renderer. A scenario whose budget runs out keeps the checks that finished. A scenario that can't run, or stages
/// that can't be opened again, stop the rest, keeping the results so far.
fn run_stage(
    browser: &mut browser::Browser,
    stages: &mut Stages<'_>,
    (keys, options): (Vec<String>, &Value),
    budget: Budget,
) -> Result<Checked> {
    let mut scenarios = Vec::new();
    let count = keys.len();
    let stop = |scenarios: Vec<ScenarioChecks>, error: anyhow::Error| -> Result<Checked> {
        if scenarios.is_empty() {
            return Err(error);
        }
        Ok(Checked {
            scenarios,
            stopped: Some(error),
        })
    };
    for (index, key) in keys.into_iter().enumerate() {
        let mut run = run_scenario(browser, stages, &key, options, budget);
        let retried = stages.crashed();
        if retried {
            if let Err(error) = stages.renew(browser, Instant::now() + CHECKS_TIMEOUT) {
                return stop(scenarios, error);
            }
            run = run_scenario(browser, stages, &key, options, budget);
        }
        let mut checked = match run {
            Ok(checked) => checked,
            Err(error) => return stop(scenarios, error),
        };
        checked.retried = retried;
        scenarios.push(checked);
        if index + 1 < count
            && let Err(error) = stages.renew(browser, Instant::now() + CHECKS_TIMEOUT)
        {
            return Ok(Checked {
                scenarios,
                stopped: Some(error),
            });
        }
    }
    Ok(Checked { scenarios, stopped: None })
}

/// Test builds only: crash the first check page's renderer process once the next scenario's checks have started, as
/// a renderer process that runs out of memory does. The shipped binary has no way to.
#[cfg(test)]
static CRASH_NEXT_RUN: std::sync::atomic::AtomicBool = std::sync::atomic::AtomicBool::new(false);

/// Opens (or opens again) the stage at `url` on `session`, and waits until it is ready.
fn open_stage(browser: &mut browser::Browser, session: &str, url: &str, deadline: Instant) -> Result<()> {
    let navigated = browser.call("Page.navigate", json!({"url": url}), Some(session), deadline)?;
    if let Some(error) = navigated["errorText"].as_str() {
        bail!("The browser could not open the Inspector: {error}");
    }
    wait_for_stage(browser, session, deadline)
}

/// Runs scenario `key`'s checks across the stages of `sessions`, each part every `sessions.len()`th check (its
/// `part`), reading their progress (`window.projectionsStage.checkProgress()`) until they all finish or the `budget`,
/// measured from their first renders once they have finished, runs out. The parts' results, taken in turn, are the
/// checks' in order ([`merged`]).
fn run_scenario(browser: &mut browser::Browser, stages: &Stages<'_>, key: &str, options: &Value, budget: Budget) -> Result<ScenarioChecks> {
    let started = Instant::now();
    let sessions = stages.sessions();
    let count = sessions.len();
    let mut part_started = Vec::with_capacity(count);
    for (index, session) in sessions.iter().enumerate() {
        part_started.push(Instant::now());
        let mut part = options.clone();
        if count > 1 {
            part["part"] = json!({"index": index, "of": count});
        }
        evaluate(
            browser,
            session,
            started + CHECKS_TIMEOUT,
            &format!("window.projectionsStage.startChecks({}, {})", serde_json::to_string(key)?, part),
        )?;
    }
    #[cfg(test)]
    if CRASH_NEXT_RUN.swap(false, std::sync::atomic::Ordering::SeqCst) {
        // `Page.crash` never answers: the page is gone.
        let _ = browser.call("Page.crash", json!({}), Some(sessions[0]), Instant::now() + Duration::from_secs(1));
    }
    // A page whose renderer process crashed never answers again: a read of it stops as soon as the crash is known, and
    // its scenario with it, rather than waiting out the read or the budget.
    let crashed = |session: &str| {
        stages
            .host
            .crashed(session)
            .then(|| "A check page's renderer process crashed".to_owned())
    };
    let mut read = |index: usize, by: Instant| match evaluate_until(
        browser,
        sessions[index],
        by,
        "JSON.stringify(window.projectionsStage.checkProgress())",
        &|| crashed(sessions[index]),
    ) {
        Ok(read) => Ok(Some(serde_json::from_str(read.as_str().unwrap_or("{}"))?)),
        Err(error) if crashed(sessions[index]).is_some() => Err(error),
        // A page too busy to answer in time is still running its checks. Anything else (a cancellation, a browser that
        // went away) ends the run.
        Err(_) if Instant::now() >= by => Ok(None),
        Err(error) => Err(error),
    };
    let (checks, ran_out) = poll_parts(
        budget,
        (started, &part_started),
        &Instant::now,
        &mut || thread::sleep(PROGRESS_POLL),
        &mut read,
    )?;
    Ok(ScenarioChecks {
        key: key.to_owned(),
        checks: Value::Array(checks),
        ran_out,
        retried: false,
    })
}

/// Reads the progress of a check run's parts, started when `part_started` says, with `read` (a part's progress, or none
/// when its page didn't answer by the time given) every `wait`, until they have all finished or the `budget`, from
/// `started` by `clock`, runs out: their results in order ([`merged`]), and, when it ran out, the check running then,
/// if one was.
fn poll_parts(
    budget: Budget,
    (started, part_started): (Instant, &[Instant]),
    clock: &dyn Fn() -> Instant,
    wait: &mut dyn FnMut(),
    read: &mut dyn FnMut(usize, Instant) -> Result<Option<Value>>,
) -> Result<(Vec<Value>, Option<RanOut>)> {
    let count = part_started.len();
    let mut last = vec![json!({"finished": []}); count];
    loop {
        wait();
        let mut unanswered = vec![false; count];
        for index in 0..count {
            if last[index]["done"] == true {
                continue;
            }
            // Each read ends by the budget's end, so a run that finishes after it never passes.
            let read_by = (clock() + PROGRESS_RESPONSE).min(started + budget.limit(measured(&last)));
            match read(index, read_by)? {
                Some(progress) => last[index] = progress,
                // The last progress read stands.
                None => unanswered[index] = true,
            }
        }
        if let Some(error) = last.iter().find(|part| part["done"] == true && part["error"].is_string()) {
            bail!("{}", error["error"].as_str().unwrap_or_default());
        }
        if last.iter().all(|part| part["done"] == true) {
            return Ok((merged(&last).0, None));
        }
        let measured = measured(&last);
        if clock() >= started + budget.limit(measured) {
            // A page that stopped answering took the rest of the budget, and the pages read after it were read too late:
            // each that didn't answer gets one more brief read, so what the others finished counts. The run still ran out.
            for index in (0..count).filter(|&index| unanswered[index]) {
                if let Some(progress) = read(index, clock() + FINAL_READ)? {
                    last[index] = progress;
                }
            }
            // Each part as it stood when the budget ran out, however late it was read; then the checks that finished before
            // the first that didn't, as one page would have run them, and that one if it was running.
            let end = started + budget.limit(measured);
            let cut: Vec<Value> = last
                .iter()
                .zip(part_started)
                .map(|(progress, &at)| at_cutoff(progress, end.saturating_duration_since(at)))
                .collect();
            let last = cut;
            let (checks, (part, position)) = merged(&last);
            let running = last[part]["running"]
                .as_object()
                .filter(|_| last[part]["finished"].as_array().map_or(0, Vec::len) == position)
                .map(|running| {
                    (
                        running["id"].as_str().unwrap_or_default().to_owned(),
                        running["title"].as_str().unwrap_or_default().to_owned(),
                        Duration::from_millis(running["elapsedMs"].as_u64().unwrap_or(0)),
                    )
                });
            return Ok((checks, Some(RanOut { budget, measured, running })));
        }
    }
}

/// A part's `progress` as it stood `cutoff` after the part started, by the times it records of its checks (`times`):
/// the checks that had ended by then, and the one running then, with how long it had run. A check that ended later was
/// still running then; the ones after it hadn't started.
fn at_cutoff(progress: &Value, cutoff: Duration) -> Value {
    let cutoff = u64::try_from(cutoff.as_millis()).unwrap_or(u64::MAX);
    let finished = progress["finished"].as_array().map_or(&[][..], Vec::as_slice);
    let times = progress["times"].as_array().map_or(&[][..], Vec::as_slice);
    // Without a time for each finished check, what was read stands.
    if times.len() != finished.len() {
        return progress.clone();
    }
    let ended = times
        .iter()
        .take_while(|time| time["endMs"].as_u64().is_some_and(|end| end <= cutoff))
        .count();
    let running_from = |id: &Value, title: &Value, start: Option<u64>| {
        start.filter(|start| *start <= cutoff).map_or(
            Value::Null,
            |start| json!({"id": id, "title": title, "elapsedMs": cutoff - start, "startMs": start}),
        )
    };
    let running = match finished.get(ended) {
        Some(late) => running_from(
            &late["id"],
            &late["title"],
            times.get(ended).and_then(|time| time["startMs"].as_u64()),
        ),
        None => match progress["running"].as_object() {
            Some(running) => running_from(&running["id"], &running["title"], running["startMs"].as_u64()),
            None => Value::Null,
        },
    };
    let mut cut = progress.clone();
    cut["finished"] = json!(finished[..ended]);
    cut["times"] = json!(times[..ended]);
    cut["running"] = running;
    cut
}

/// The parts' finished checks in the order one page runs them, taking each part's in turn, up to the first that hasn't
/// finished: with that one's part and its position there.
fn merged(parts: &[Value]) -> (Vec<Value>, (usize, usize)) {
    let finished: Vec<&[Value]> = parts
        .iter()
        .map(|part| part["finished"].as_array().map_or(&[][..], Vec::as_slice))
        .collect();
    let mut checks = Vec::new();
    let mut at = 0;
    loop {
        let (part, position) = (at % parts.len(), at / parts.len());
        let Some(check) = finished[part].get(position) else {
            return (checks, (part, position));
        };
        checks.push(check.clone());
        at += 1;
    }
}

/// What the parts of a check run have measured that its budget grows with, once each has finished its first render:
/// how many checks they run together, and the slowest first render.
fn measured(parts: &[Value]) -> Option<Measured> {
    let mut checks = 0;
    let mut first_render = Duration::ZERO;
    for part in parts {
        checks += u32::try_from(part["checks"].as_u64()?).ok()?;
        first_render = first_render.max(Duration::from_millis(part["firstRenderMs"].as_u64()?));
    }
    Some(Measured { checks, first_render })
}

fn evaluate(browser: &mut browser::Browser, session: &str, deadline: Instant, expression: &str) -> Result<Value> {
    evaluate_until(browser, session, deadline, expression, &|| None)
}

/// [`evaluate`], which stops waiting with the reason `stop` gives, once it gives one ([`browser::Browser::call_until`]).
fn evaluate_until(
    browser: &mut browser::Browser,
    session: &str,
    deadline: Instant,
    expression: &str,
    stop: &dyn Fn() -> Option<String>,
) -> Result<Value> {
    let result = browser.call_until(
        "Runtime.evaluate",
        json!({"expression": expression, "awaitPromise": true, "returnByValue": true}),
        Some(session),
        deadline,
        stop,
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
mod tests;
