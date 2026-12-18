//! The stdio session against real processes: a server that never answers times out, and one that outlives its input
//! closing is stopped. The servers are one-line Node scripts.

use projections_extractor_mcp::{Stdio, Stopped, Timeouts, list};
use std::collections::BTreeMap;
use std::time::Duration;

fn environment() -> BTreeMap<String, String> {
    BTreeMap::from([("PATH".to_owned(), std::env::var("PATH").unwrap_or_default())])
}

fn timeouts() -> Timeouts {
    Timeouts {
        startup: Duration::from_secs(2),
        request: Duration::from_secs(2),
        shutdown: Duration::from_millis(500),
    }
}

fn start(script: &str) -> Stdio {
    let argv = ["node".to_owned(), "-e".to_owned(), script.to_owned()];
    Stdio::start(&argv, &std::env::temp_dir(), &environment(), 1024 * 1024, timeouts()).unwrap()
}

#[test]
fn a_server_that_never_answers_times_out() {
    let mut stdio = start("setInterval(() => {}, 1000)");
    let error = list(&mut stdio, "0").unwrap_err().to_string();
    assert!(error.contains("didn't answer initialize within 2 s"), "{error}");
    assert_ne!(stdio.finish().stopped, Stopped::Exited);
}

#[test]
fn a_server_that_outlives_its_input_is_stopped() {
    // It answers, logs to stderr, and then ignores both its input closing and being asked to exit.
    let mut stdio = start(
        "process.on('SIGTERM', () => {}); console.error('stubborn'); \
         require('readline').createInterface({input: process.stdin}).on('line', line => { const m = JSON.parse(line); \
         if (m.id !== undefined) process.stdout.write(JSON.stringify({jsonrpc: '2.0', id: m.id, result: {capabilities: {}}}) + '\\n') }); \
         setInterval(() => {}, 1000)",
    );
    let surface = list(&mut stdio, "0").unwrap();
    assert!(surface.tools.is_empty());
    let finished = stdio.finish();
    assert_ne!(finished.stopped, Stopped::Exited);
    assert!(finished.stderr.contains("stubborn"), "{}", finished.stderr);
}

/// A launcher that starts a worker and exits once its input closes, as `npx` and `uv run` can, leaves the worker in the
/// extractor's own process group: the group the runner stops when the extractor finishes, times out or is cancelled.
/// The worker holds the launcher's stderr open, and what the launcher wrote there is kept all the same.
#[cfg(unix)]
#[test]
fn what_a_launcher_starts_stays_in_the_extractors_process_group() {
    let mut stdio = start(
        "const worker = require('child_process').spawn(process.execPath, ['-e', 'setInterval(() => {}, 1000)'], {stdio: ['ignore', 'ignore', 'inherit']}); \
         console.error('worker ' + worker.pid); worker.unref(); \
         require('readline').createInterface({input: process.stdin}).on('line', line => { const m = JSON.parse(line); \
         if (m.id !== undefined) process.stdout.write(JSON.stringify({jsonrpc: '2.0', id: m.id, result: {capabilities: {}}}) + '\\n') }) \
         .on('close', () => process.exit(0))",
    );
    list(&mut stdio, "0").unwrap();
    let finished = stdio.finish();
    assert_eq!(finished.stopped, Stopped::Exited, "{}", finished.stderr);
    let worker: i32 = finished
        .stderr
        .lines()
        .find_map(|line| line.strip_prefix("worker "))
        .and_then(|pid| pid.trim().parse().ok())
        .unwrap_or_else(|| panic!("no worker pid in {:?}", finished.stderr));
    // SAFETY: getpgid and kill only read or signal the worker this test's server started.
    let (worker_group, own_group) = unsafe { (libc::getpgid(worker), libc::getpgid(0)) };
    unsafe { libc::kill(worker, libc::SIGKILL) };
    assert_eq!(worker_group, own_group, "the worker left the extractor's process group");
}
