use super::*;

fn part(finished: &[&str], done: bool) -> Value {
    json!({"finished": finished.iter().map(|id| json!({"id": id})).collect::<Vec<_>>(), "done": done})
}

fn ids(checks: &[Value]) -> Vec<&str> {
    checks.iter().filter_map(|check| check["id"].as_str()).collect()
}

#[test]
fn parts_merge_into_the_order_one_page_runs_the_checks() {
    // Five checks over three pages: a, d on the first; b, e on the second; c on the third.
    let parts = [part(&["a", "d"], true), part(&["b", "e"], true), part(&["c"], true)];
    let (checks, _) = merged(&parts);
    assert_eq!(ids(&checks), ["a", "b", "c", "d", "e"]);
}

#[test]
fn a_run_cut_short_keeps_the_checks_before_the_first_unfinished_one() {
    // The second page is still on its second check (e): f, after it on the third page, finished but isn't kept.
    let parts = [part(&["a", "d"], false), part(&["b"], false), part(&["c", "f"], false)];
    let (checks, first) = merged(&parts);
    assert_eq!(ids(&checks), ["a", "b", "c", "d"]);
    assert_eq!(first, (1, 1));
}

/// A part's progress: its finished checks, each with when it started and ended (seconds from the part's start), and
/// the one running since when.
fn progress(finished: &[(&str, f64, f64)], running: Option<(&str, f64)>, done: bool) -> Value {
    let ms = |seconds: f64| (seconds * 1000.0).round() as u64;
    json!({
        "checks": 2,
        "firstRenderMs": 100,
        "finished": finished.iter().map(|(id, ..)| json!({"id": id, "title": id})).collect::<Vec<_>>(),
        "times": finished.iter().map(|(_, start, end)| json!({"startMs": ms(*start), "endMs": ms(*end)})).collect::<Vec<_>>(),
        "running": running.map(|(id, since)| json!({"id": id, "title": id, "elapsedMs": 0, "startMs": ms(since)})),
        "done": done,
    })
}

/// A page's answer to a progress read at a time on a clock it may move, by its part: its progress, or none.
type FakePage<'a> = dyn FnMut(&std::cell::Cell<Instant>, usize, Instant) -> Option<Value> + 'a;

/// Polls `parts` parts against a 10 s budget on a clock that each `wait` moves on a poll, with `read` given the clock.
fn poll(parts: usize, read: &mut FakePage<'_>) -> (Vec<Value>, Option<RanOut>) {
    use std::cell::Cell;
    let started = Instant::now();
    let now = Cell::new(started);
    let part_started = vec![started; parts];
    let mut wait = || now.set(now.get() + PROGRESS_POLL);
    let mut read = |index: usize, by: Instant| Ok(if now.get() >= by { None } else { read(&now, index, by) });
    poll_parts(
        Budget::Given(Duration::from_secs(10)),
        (started, &part_started),
        &|| now.get(),
        &mut wait,
        &mut read,
    )
    .unwrap()
}

fn elapsed(now: &std::cell::Cell<Instant>, started: Instant) -> f64 {
    now.get().duration_since(started).as_secs_f64()
}

#[test]
fn a_page_that_stops_answering_doesnt_keep_the_others_finished_checks_from_counting() {
    let started = Instant::now();
    // Three pages, a d on the first, b e on the second, c on the third. The first finishes a and, from 2 s, stops
    // answering, so each read of it takes all the time it is given; the second finishes b at 5 s and e at 6 s.
    let (checks, ran_out) = poll(3, &mut |now, index, by| {
        let at = elapsed(now, started);
        match index {
            0 if at >= 2.0 => {
                now.set(by);
                None
            }
            0 => Some(progress(&[("a", 0.1, 1.0)], Some(("d", 1.0)), false)),
            1 if at >= 6.0 => Some(progress(&[("b", 0.1, 5.0), ("e", 5.0, 6.0)], Some(("f", 6.0)), false)),
            1 if at >= 5.0 => Some(progress(&[("b", 0.1, 5.0)], Some(("e", 5.0)), false)),
            1 => Some(progress(&[], Some(("b", 0.1)), false)),
            _ => Some(progress(&[("c", 0.1, 1.0)], None, true)),
        }
    });
    // Without a last read of the second page, its progress from before 2 s stands: b still running, and failed.
    assert_eq!(ids(&checks), ["a", "b", "c"]);
    assert_eq!(ran_out.unwrap().running.map(|(id, ..)| id).as_deref(), Some("d"));
}

#[test]
fn a_check_that_ends_after_the_budget_was_running_when_it_ran_out() {
    let started = Instant::now();
    // Two pages, a c on the first, b on the second. The first stops answering at 2 s with a running, and answers
    // again at 10.5 s, a having ended at 10.3 s, after the 10 s budget.
    let (checks, ran_out) = poll(2, &mut |now, index, by| {
        let at = elapsed(now, started);
        match index {
            0 if at >= 2.0 && by > started + Duration::from_secs_f64(10.5) => {
                now.set(started + Duration::from_secs_f64(10.5));
                Some(progress(&[("a", 0.1, 10.3)], Some(("c", 10.3)), false))
            }
            0 if at >= 2.0 => {
                now.set(by);
                None
            }
            0 => Some(progress(&[], Some(("a", 0.1)), false)),
            _ => Some(progress(&[("b", 0.1, 1.0)], None, true)),
        }
    });
    assert_eq!(ids(&checks), Vec::<&str>::new());
    let (id, _, ran) = ran_out.unwrap().running.unwrap();
    assert_eq!((id.as_str(), ran), ("a", Duration::from_millis(9_900)));
}

#[test]
fn parts_measure_their_checks_together_and_the_slowest_first_render() {
    let parts = [
        json!({"checks": 19, "firstRenderMs": 400}),
        json!({"checks": 19, "firstRenderMs": 650}),
        json!({"checks": 18, "firstRenderMs": 500}),
    ];
    assert_eq!(
        measured(&parts),
        Some(Measured {
            checks: 56,
            first_render: Duration::from_millis(650)
        })
    );
    assert_eq!(
        measured(&parts[..2].iter().cloned().chain([json!({"checks": 18})]).collect::<Vec<_>>()),
        None
    );
}

/// A check page whose renderer process crashes (here by `Page.crash`, as one that runs out of memory does) costs its
/// scenario a second run in fresh pages, never a failure, and the step says so. Needs Chrome, Chromium or Edge and
/// the built Inspector client: skipped without them, except in CI.
#[tokio::test(flavor = "multi_thread")]
async fn a_scenario_whose_page_crashes_runs_again_in_fresh_pages() {
    let required = std::env::var_os("CI").is_some();
    let executable = match browser::find(None) {
        Ok(path) => path,
        Err(error) if !required => return eprintln!("skipping: {error}"),
        Err(error) => panic!("{error}"),
    };
    if let Err(error) = assets::inspector_assets() {
        assert!(!required, "{error}");
        return eprintln!("skipping: {error}");
    }
    let directory = tempfile::tempdir().unwrap();
    let graph = |id: &str| json!({"protocolVersion": 0, "schema": "graph/v0", "entities": [{"id": id, "kind": "service", "label": id}], "relationships": []});
    let file = directory.path().join("scenarios.json");
    let scenarios = json!({"format": "projections.scenarios", "version": 0, "title": "Crash", "scenarios": [
        {"id": "first", "title": "First", "renderer": "graph", "extraction": graph("a")},
        {"id": "second", "title": "Second", "renderer": "graph", "extraction": graph("b")},
    ]});
    std::fs::write(&file, scenarios.to_string()).unwrap();
    let sources = vec![file];
    let loaded = crate::fixtures::load(&sources, &[], "", true, false);
    let keys: Vec<String> = loaded.value["scenarios"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|scenario| scenario["key"].as_str().map(str::to_owned))
        .collect();
    assert_eq!(keys.len(), 2, "{}", loaded.value);
    let checks = vec!["legend".to_owned()];
    CRASH_NEXT_RUN.store(true, std::sync::atomic::Ordering::SeqCst);
    let checked = renderer_checks(
        Scenarios {
            sources: &sources,
            bundle: None,
            trust: false,
            keys: &keys,
            checks: &checks,
        },
        (&executable, browser::Sandbox::default()),
        &browser::Pool::single_use(),
        None,
        Arc::new(AtomicBool::new(false)),
    )
    .await
    .unwrap();
    assert!(checked.stopped.is_none(), "{:?}", checked.stopped);
    let [first, second] = checked.scenarios.as_slice() else {
        panic!("two scenarios ran: {}", checked.scenarios.len())
    };
    assert!(first.retried && !second.retried);
    for scenario in [first, second] {
        assert!(scenario.ran_out.is_none());
        assert_eq!(ids(scenario.checks.as_array().unwrap()), ["legend"], "{}", scenario.checks);
    }
}
