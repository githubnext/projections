//! Tools that check and test projections, run comparator tests and prepare the environment.

use std::{fmt::Write as _, time::Duration};

use serde_json::{Value, json};

use super::{Answer, Failure, OnDrop, Outcome, POLL, get, plural, post, text};
use crate::service::Service;

pub(super) async fn prepare(service: &Service, input: &Value) -> Answer {
    let mut body = json!({});
    for key in ["revision", "steps", "force"] {
        if !input[key].is_null() {
            body[key] = input[key].clone();
        }
    }
    let created = post(service, "/api/prepare", &body).await?;
    let id = text(&created["id"]).to_owned();
    let mut cancel = OnDrop(Some({
        let id = id.clone();
        move || service.cancel_prepare(&id)
    }));
    let run = loop {
        let run = get(service, &format!("/api/prepare/{id}")).await?;
        if run["status"] != "running" {
            break run;
        }
        tokio::time::sleep(POLL).await;
    };
    cancel.disarm();
    if run["status"] != "succeeded" {
        let log = text(&run["log"]);
        let tail: Vec<&str> = log.lines().collect();
        return Err(Failure(format!(
            "Preparing {}: {}{}",
            text(&run["status"]),
            text(&run["error"]),
            if tail.is_empty() {
                String::new()
            } else {
                format!("\nThe log ends:\n{}", tail[tail.len().saturating_sub(20)..].join("\n"))
            }
        )));
    }
    let report = &run["report"];
    let mut summary = format!(
        "Prepared {} ({}):\n",
        if report["target"] == "working-tree" {
            "the working tree".to_owned()
        } else {
            format!("the workspace for {}", text(&report["target"]))
        },
        text(&report["root"])
    );
    for step in report["steps"].as_array().into_iter().flatten() {
        let _ = writeln!(
            summary,
            "- {}: {}",
            text(&step["id"]),
            if step["status"] == "current" {
                "up to date".to_owned()
            } else {
                format!("ran in {} ms", step["durationMs"])
            }
        );
    }
    Ok(Outcome::new(summary, report.clone()))
}

/// The strings of `input[key]`, an array.
fn strings(input: &Value, key: &str) -> Vec<String> {
    input[key]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|item| item.as_str().map(str::to_owned))
        .collect()
}

/// Runs `options` for the `check` or `test` tool and summarizes the report: each projection's steps, with a failed
/// run as the tool's error.
async fn run(runner: &crate::runtime::Runner, options: crate::check::Options) -> Answer {
    let cancel = runner.cancel.clone();
    let _cancel = OnDrop(Some(move || cancel.store(true, std::sync::atomic::Ordering::SeqCst)));
    let report = crate::check::check(runner, options).await?;
    let projections: Vec<Value> = report["projections"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|projection| {
            let steps: Vec<Value> = projection["steps"]
                .as_array()
                .into_iter()
                .flatten()
                .map(|step| {
                    let mut value = json!({"id": step["id"], "title": step["title"], "status": step["status"], "message": step["message"]});
                    // A failed scenario's rerun, the test command a moving step runs under, and a rules step's
                    // findings at their places, for an editor's problems.
                    for key in ["rerun", "moving", "problems"] {
                        if let Some(field) = step.get(key) {
                            value[key] = field.clone();
                        }
                    }
                    value
                })
                .collect();
            json!({"id": projection["id"], "title": projection["title"], "ok": projection["ok"], "steps": steps})
        })
        .collect();
    let mut structured = json!({"ok": report["ok"], "projections": projections});
    if let Some(kinds) = report.get("kinds") {
        structured["kinds"] = kinds.clone();
    }
    let mut outcome = Outcome::new(crate::check::text(&report), structured);
    outcome.error = report["ok"] != true;
    Ok(outcome)
}

/// The options both tools start from: the projections asked for, and 60 seconds per renderer scenario.
fn options(runner: &crate::runtime::Runner, input: &Value, mode: crate::check::Mode, render: bool) -> crate::check::Options {
    crate::check::Options {
        ids: strings(input, "projections"),
        render,
        scenarios: strings(input, "scenarios"),
        only: strings(input, "checks"),
        browser: None,
        sandbox: crate::browser::Sandbox::from_environment(),
        png: None,
        from: None,
        timeout: Some(Duration::from_secs(60)),
        cancel: runner.cancel.clone(),
        update: false,
        coverage: input["coverage"] == true,
        parity: None,
        strict_determinism: false,
        mode,
        execution: Vec::new(),
    }
}

/// `check`: with `scope: static`, validation only; with `scope: all`, the default until a later release, every step, as
/// a bare `projections check` runs them, each that moves saying so (deprecations: check-runs-tests).
pub(super) async fn check(service: &Service, input: &Value) -> Answer {
    let runner = service.runner().without_trials();
    let narrows = !(strings(input, "scenarios").is_empty() && strings(input, "checks").is_empty());
    if input["scope"] == "static" {
        if input["render"] == true || narrows {
            return Err(Failure::from(
                "scope static runs no browser: call test with kinds [\"renderers\"] to run the renderer checks, with its scenarios and checks",
            ));
        }
        return run(&runner, options(&runner, input, crate::check::Mode::Static, false)).await;
    }
    if input["render"] != true && narrows {
        return Err(Failure::from(
            "scenarios and checks narrow the renderer checks, which run only with render: pass render: true",
        ));
    }
    let render = input["render"] == true;
    run(&runner, options(&runner, input, crate::check::Mode::Check, render)).await
}

/// `test`: the kinds of test asked for (every one by default), as `projections test` runs them, with the renderer checks
/// in a headless browser unless `browser: false`.
pub(super) async fn test(service: &Service, input: &Value) -> Answer {
    use crate::check::Kind;
    let runner = service.runner().without_trials();
    let mut kinds = Vec::new();
    for name in strings(input, "kinds") {
        let Some(kind) = Kind::ALL.into_iter().find(|kind| kind.name() == name) else {
            return Err(Failure(format!(
                "No kind of test {name}: the kinds are comparators, rules, extractors and renderers"
            )));
        };
        kinds.push(kind);
    }
    let browser = input["browser"] != false;
    let renders = kinds.is_empty() || kinds.contains(&Kind::Renderers);
    let narrows = !(strings(input, "scenarios").is_empty() && strings(input, "checks").is_empty());
    if narrows && !(renders && browser) {
        return Err(Failure::from(
            "scenarios and checks narrow the renderer checks, which run only with the renderers kind and a browser",
        ));
    }
    let mode = crate::check::Mode::Test(crate::check::Test {
        kinds,
        ci: crate::runtime::in_ci(),
    });
    run(&runner, options(&runner, input, mode, renders && browser)).await
}

/// A comparator test run's results: per file and projection, counts and failures.
pub(super) fn summarize_tests(results: &Value) -> (String, Value) {
    let mut out = String::new();
    let mut items = Vec::new();
    let results: Vec<&Value> = results["results"].as_array().into_iter().flatten().collect();
    if results.is_empty() {
        out.push_str("No comparator tests here: add comparator.test.yaml beside a comparator file comparator.yaml (or X.comparator.test.yaml beside X.comparator.yaml).\n");
    }
    for result in &results {
        let cases: Vec<&Value> = result["cases"].as_array().into_iter().flatten().collect();
        let count = |status: &str| cases.iter().filter(|case| case["status"] == status).count();
        let (passed, failed, skipped) = (count("pass"), count("fail"), count("skip"));
        let diagnostics = result["diagnostics"].as_array().map_or(0, Vec::len);
        let _ = writeln!(
            out,
            "{} ({}): {}",
            text(&result["path"]),
            result["projection"]
                .as_str()
                .map(|id| format!("projection {id}"))
                .unwrap_or_else(|| "no projection".to_owned()),
            if diagnostics > 0 {
                format!("the test file is invalid ({})", plural(diagnostics, "problem", "problems"))
            } else {
                format!("{passed} pass, {failed} fail, {skipped} skip")
            }
        );
        out.push_str(&crate::comparator_tests::text(result));
        for case in cases.iter().filter(|case| case["status"] == "skip") {
            let _ = writeln!(out, "         skip {}: {}", text(&case["name"]), text(&case["message"]));
        }
        if let Some(written) = result["written"].as_array() {
            let names: Vec<&str> = written.iter().filter_map(Value::as_str).collect();
            let _ = writeln!(out, "  wrote {}", names.join(", "));
        }
        let summary: Vec<Value> = cases
            .iter()
            .map(|case| json!({"name": case["name"], "status": case["status"], "message": case["message"]}))
            .collect();
        let mut item = json!({"path": result["path"], "projection": result["projection"], "passed": passed,
            "failed": failed, "skipped": skipped, "diagnostics": result["diagnostics"], "cases": summary,
            "written": result["written"]});
        if let Some(coverage) = result.get("coverage").filter(|coverage| !coverage["summary"].is_null()) {
            let _ = writeln!(
                out,
                "  coverage of {}: {}",
                text(&coverage["comparator"]),
                projections_rules_yaml::coverage::summary_text(&coverage["summary"])
            );
            item["coverage"] = json!({"comparator": coverage["comparator"], "summary": coverage["summary"],
                "uncovered": coverage["uncovered"], "excluded": coverage["excluded"]});
        }
        items.push(item);
    }
    let ok = items.iter().all(|item| item["failed"] == 0 && item["diagnostics"].is_null());
    (out, json!({"ok": ok, "results": items}))
}

pub(super) fn tests_request(input: &Value) -> Value {
    let mut body = json!({});
    for key in ["path", "cases", "projection", "coverage"] {
        if !input[key].is_null() {
            body[key] = input[key].clone();
        }
    }
    body
}

pub(super) async fn run_comparator_tests(service: &Service, input: &Value) -> Answer {
    let results = post(service, "/api/comparator-tests/run", &tests_request(input)).await?;
    let (text, structured) = summarize_tests(&results);
    let mut outcome = Outcome::new(text, structured);
    outcome.error = outcome.structured["ok"] != true;
    Ok(outcome)
}
