//! A process's memory ceiling: one that holds more is stopped and fails, saying so, and one within it runs as it
//! would without one. The child is this test binary again, running [`allocates`].

use super::{Bounds, Runner};
use std::collections::BTreeMap;
use std::time::{Duration, Instant};

/// What tells [`allocates`] to allocate rather than return at once.
const ALLOCATE: &str = "PROJECTIONS_TEST_ALLOCATE";
const MIB: u64 = 1024 * 1024;

/// The child: with [`ALLOCATE`] set, it fills memory a chunk at a time, as a runaway hook would, then waits; without,
/// it holds little and exits after a few of the watch's samples.
#[test]
#[ignore = "the child the memory ceiling tests start"]
fn allocates() {
    if std::env::var_os(ALLOCATE).is_none() {
        // Alive for several of the watch's samples, so the test within its ceiling is measured too.
        std::thread::sleep(Duration::from_millis(200));
        return;
    }
    let mut held: Vec<Vec<u8>> = Vec::new();
    for _ in 0..256 {
        held.push(vec![1u8; 16 * MIB as usize]);
        std::thread::sleep(Duration::from_millis(2));
    }
    std::thread::sleep(Duration::from_secs(60));
    assert!(!held.is_empty());
}

/// Runs [`allocates`] as a child under a memory ceiling of `ceiling` bytes, with `environment`.
fn run(ceiling: u64, environment: &[(&str, &str)]) -> anyhow::Result<()> {
    let directory = tempfile::tempdir().unwrap();
    let runner = Runner::new(directory.path().into(), false);
    let program = std::env::current_exe().unwrap().to_string_lossy().into_owned();
    let argv: Vec<String> = [
        program.as_str(),
        "runtime::process::tests::allocates",
        "--exact",
        "--ignored",
        "--test-threads=1",
    ]
    .map(str::to_owned)
    .to_vec();
    let environment: BTreeMap<String, String> = environment
        .iter()
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    let bounds = Bounds {
        stdout: MIB as usize,
        drain: MIB as usize,
        log: None,
        memory: Some((ceiling, "as the test sets")),
        running: None,
        result: None,
        workspace: None,
        own: false,
        // This executable, as the runner launches a built-in: the only process it holds to a memory ceiling.
        builtin: true,
        purpose: "test",
    };
    runner
        .run_within(&argv, directory.path(), None, 120_000, &environment, &bounds)
        .map(|_| ())
}

#[test]
fn a_process_past_its_memory_ceiling_is_stopped_and_says_so() {
    let start = Instant::now();
    let error = run(256 * MIB, &[(ALLOCATE, "1")]).unwrap_err();
    let message = format!("{error:#}");
    assert!(
        message.contains("held more than 256 MiB of memory and was stopped (as the test sets)"),
        "{message}"
    );
    // Stopped as it crossed the ceiling, not when it finished or timed out.
    assert!(start.elapsed() < Duration::from_secs(30), "{:?}", start.elapsed());
}

#[test]
fn a_process_within_its_memory_ceiling_runs_as_it_would() {
    run(256 * MIB, &[]).unwrap();
}

/// A prepare step's relative program (`.venv/bin/python`) is found from the step's directory, not this process's. A step
/// runs only under `--trust`, so a program in the repository runs.
#[test]
fn a_step_s_relative_program_is_found_from_its_directory() {
    let directory = tempfile::tempdir().unwrap();
    std::fs::create_dir(directory.path().join("bin")).unwrap();
    let name = format!("bin/child{}", std::env::consts::EXE_SUFFIX);
    let own = std::env::current_exe().unwrap();
    if std::fs::hard_link(&own, directory.path().join(&name)).is_err() {
        std::fs::copy(&own, directory.path().join(&name)).unwrap();
    }
    let runner = Runner::new(directory.path().into(), true);
    let argv: Vec<String> = [name.as_str(), "runtime::process::tests::allocates", "--exact", "--ignored"]
        .map(str::to_owned)
        .to_vec();
    let environment: BTreeMap<String, String> = ["SystemRoot", "PATH"]
        .into_iter()
        .filter_map(|key| Some((key.to_owned(), std::env::var(key).ok()?)))
        .collect();
    let log = directory.path().join("log");
    let status = runner
        .run_logged(
            &argv,
            directory.path(),
            directory.path(),
            &environment,
            Duration::from_secs(120),
            &log,
            MIB,
        )
        .unwrap();
    assert!(status.success(), "{}", std::fs::read_to_string(&log).unwrap());
}

#[test]
fn paths_are_split_into_command_lines_within_the_budget_in_order() {
    use super::paths::path_chunks;
    use crate::runtime::constants::PATH_ARGUMENT_OVERHEAD;
    // No paths is one run with none, which Git reads as every path.
    assert_eq!(path_chunks(&[], 100), [&[] as &[&str]]);
    let budget = 2 * (4 + PATH_ARGUMENT_OVERHEAD);
    let paths = ["aaaa", "bbbb", "cccc", "dddd", "eeee"];
    assert_eq!(path_chunks(&paths, budget), [&paths[..2], &paths[2..4], &paths[4..]]);
    // A path longer than the budget runs alone.
    let long = "x".repeat(budget);
    let paths = ["a", long.as_str(), "b"];
    assert_eq!(path_chunks(&paths, budget), [&paths[..1], &paths[1..2], &paths[2..]]);
}

#[test]
fn a_failure_names_a_bare_program_as_written_not_as_the_file_found_for_it() {
    let (repository, machine) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::write(machine.path().join("tool"), "#!/bin/sh\nexit 1\n").unwrap();
        std::fs::set_permissions(machine.path().join("tool"), std::fs::Permissions::from_mode(0o755)).unwrap();
    }
    #[cfg(windows)]
    std::fs::write(machine.path().join("tool.cmd"), "@exit /b 1\r\n").unwrap();
    let mut environment = BTreeMap::from([("PATH".to_owned(), machine.path().to_string_lossy().into_owned())]);
    if let Ok(root) = std::env::var("SystemRoot") {
        environment.insert("SystemRoot".to_owned(), root);
    }
    let runner = Runner::new(repository.path().to_path_buf(), false);
    let error = runner
        .run_argv(&["tool".to_owned()], repository.path(), None, 30_000, &environment)
        .unwrap_err();
    let message = format!("{error:#}");
    assert!(message.starts_with("tool exited with "), "{message}");
}

/// What tells [`leaves_a_holder`] to start [`holds_its_output`] outside its process group, and that one to hold on.
#[cfg(unix)]
const LEAVE_HOLDER: &str = "PROJECTIONS_TEST_LEAVE_HOLDER";

/// What tells [`leaves_a_holder`] to run on after it starts the holder, past the test's timeout.
#[cfg(unix)]
const LINGER: &str = "PROJECTIONS_TEST_LINGER";

/// The child: it starts [`holds_its_output`] in a process group of its own, which inherits its stdout and stderr, as a
/// daemon or a credential helper would, and ends at once.
#[cfg(unix)]
#[test]
#[ignore = "the child the held-output test starts"]
#[expect(clippy::zombie_processes, reason = "it leaves the holder running: that is what the test needs")]
fn leaves_a_holder() {
    use std::os::unix::process::CommandExt;
    if std::env::var_os(LEAVE_HOLDER).is_none() {
        return;
    }
    std::process::Command::new(std::env::current_exe().unwrap())
        .args([
            "runtime::process::tests::holds_its_output",
            "--exact",
            "--ignored",
            "--test-threads=1",
        ])
        .process_group(0)
        .spawn()
        .unwrap();
    if std::env::var_os(LINGER).is_some() {
        std::thread::sleep(Duration::from_secs(30));
    }
}

/// The process [`leaves_a_holder`] leaves behind: it holds the pipes it inherited for longer than the test waits.
#[cfg(unix)]
#[test]
#[ignore = "the process the held-output test's child leaves behind"]
fn holds_its_output() {
    use std::io::Write;
    if std::env::var_os(LEAVE_HOLDER).is_none() {
        return;
    }
    if std::env::var_os(WRITE_LATE).is_none() {
        std::thread::sleep(Duration::from_secs(20));
        return;
    }
    // Past the runner's bound, more than it keeps of stderr, so a reader still running would write its log.
    std::thread::sleep(Duration::from_secs(7));
    let late = "late\n".repeat(2 * MIB as usize / 5);
    let _ = std::io::stdout().write_all(late.as_bytes());
    let _ = std::io::stderr().write_all(late.as_bytes());
}

/// What tells [`holds_its_output`] to write past the runner's bound rather than hold still.
#[cfg(unix)]
const WRITE_LATE: &str = "PROJECTIONS_TEST_WRITE_LATE";

/// Runs [`leaves_a_holder`] within `timeout_ms`, with `environment` added: the error, and how long the run took.
#[cfg(unix)]
fn leave_a_holder(timeout_ms: u64, environment: &[(&str, &str)]) -> (String, Duration) {
    let (message, took, _) = leave_a_holder_logged(timeout_ms, environment);
    (message, took)
}

/// [`leave_a_holder`] with a log: the error, how long the run took, and the log's path, in a directory kept for the
/// test.
#[cfg(unix)]
fn leave_a_holder_logged(timeout_ms: u64, environment: &[(&str, &str)]) -> (String, Duration, tempfile::TempDir) {
    let directory = tempfile::tempdir().unwrap();
    let log = directory.path().join("stderr.log");
    let runner = Runner::new(directory.path().into(), false);
    let program = std::env::current_exe().unwrap().to_string_lossy().into_owned();
    let argv: Vec<String> = [
        program.as_str(),
        "runtime::process::tests::leaves_a_holder",
        "--exact",
        "--ignored",
        "--test-threads=1",
    ]
    .map(str::to_owned)
    .to_vec();
    let environment: BTreeMap<String, String> = [(LEAVE_HOLDER, "1")]
        .iter()
        .chain(environment)
        .map(|(key, value)| ((*key).to_owned(), (*value).to_owned()))
        .collect();
    let bounds = Bounds {
        stdout: MIB as usize,
        drain: MIB as usize,
        log: Some(&log),
        memory: None,
        running: None,
        result: None,
        workspace: None,
        own: false,
        builtin: true,
        purpose: "test",
    };
    let start = Instant::now();
    let error = runner
        .run_within(&argv, directory.path(), None, timeout_ms, &environment, &bounds)
        .unwrap_err();
    (format!("{error:#}"), start.elapsed(), directory)
}

#[cfg(unix)]
#[test]
fn a_process_that_leaves_another_holding_its_output_fails_saying_so_rather_than_waiting() {
    let (message, took) = leave_a_holder(120_000, &[]);
    assert!(message.contains("ended, but its stdout stayed open"), "{message}");
    assert!(message.contains("outside its process group"), "{message}");
    // Within the bound of the child's end, not when the holder lets go.
    assert!(took < Duration::from_secs(15), "{took:?}");
}

/// A run that timed out fails with its timeout, though what it left behind holds its output too.
#[cfg(unix)]
#[test]
fn a_timed_out_process_that_leaves_another_holding_its_output_fails_with_its_timeout() {
    let (message, took) = leave_a_holder(1_000, &[(LINGER, "1")]);
    assert!(message.contains("timed out after 1000 ms"), "{message}");
    assert!(!message.contains("stayed open"), "{message}");
    assert!(took < Duration::from_secs(15), "{took:?}");
}

/// What a process left holding the pipes writes after the runner stopped waiting for it never reaches the run's log.
#[cfg(unix)]
#[test]
fn what_a_holder_writes_after_the_run_stopped_waiting_never_reaches_its_log() {
    let (message, _, directory) = leave_a_holder_logged(120_000, &[(WRITE_LATE, "1")]);
    assert!(message.contains("stayed open"), "{message}");
    let log = directory.path().join("stderr.log");
    let before = std::fs::read(&log).ok();
    // Past when the holder writes.
    std::thread::sleep(Duration::from_secs(8));
    assert_eq!(std::fs::read(&log).ok(), before);
}

/// A prepare step's log holds what its caller writes once the step has failed, not what a process it left writes later.
#[cfg(unix)]
#[test]
fn a_prepare_step_s_log_keeps_what_is_written_after_it_whatever_it_left_behind_writes() {
    let directory = tempfile::tempdir().unwrap();
    let runner = Runner::new(directory.path().into(), true);
    let program = std::env::current_exe().unwrap().to_string_lossy().into_owned();
    let argv: Vec<String> = [
        program.as_str(),
        "runtime::process::tests::leaves_a_holder",
        "--exact",
        "--ignored",
        "--test-threads=1",
    ]
    .map(str::to_owned)
    .to_vec();
    let environment = BTreeMap::from([(LEAVE_HOLDER.to_owned(), "1".to_owned()), (WRITE_LATE.to_owned(), "1".to_owned())]);
    let log = directory.path().join("prepare.log");
    let error = runner
        .run_logged(
            &argv,
            directory.path(),
            directory.path(),
            &environment,
            Duration::from_secs(120),
            &log,
            MIB,
        )
        .unwrap_err();
    assert!(format!("{error:#}").contains("stayed open"), "{error:#}");
    // As the caller writes the step's failure.
    std::fs::write(&log, "the step failed\n").unwrap();
    std::thread::sleep(Duration::from_secs(8));
    assert_eq!(std::fs::read_to_string(&log).unwrap(), "the step failed\n");
}

/// The line the run's record holds for the start that ran in `directory`, if it holds one.
#[cfg(unix)]
fn recorded_in(directory: &std::path::Path) -> Option<String> {
    let shown = format!(" in {}: ", directory.display());
    super::started::listed().into_iter().find(|line| line.contains(&shown))
}

/// This process's `PATH`, alone.
#[cfg(unix)]
fn path_only() -> BTreeMap<String, String> {
    std::env::var("PATH").map(|path| ("PATH".to_owned(), path)).into_iter().collect()
}

/// `script`, run by `/bin/sh`.
#[cfg(unix)]
fn shell(script: &str) -> Vec<String> {
    vec!["/bin/sh".to_owned(), "-c".to_owned(), script.to_owned()]
}

// Every way the runner or a probe stops a program for its deadline records that it timed out and was stopped, and a
// program that ends within it records how it ended.
#[cfg(unix)]
#[test]
fn a_program_stopped_for_its_deadline_is_recorded_as_timed_out_however_it_was_run() {
    type Run = fn(&std::path::Path, &str);
    let runs: [(&str, Run); 3] = [
        ("the runner's run_argv", |directory, script| {
            let runner = Runner::new(directory.into(), false);
            let _ = runner.run_argv(&shell(script), directory, None, 300, &path_only());
        }),
        ("the runner's run_logged", |directory, script| {
            let runner = Runner::new(directory.into(), true);
            let log = directory.join("step.log");
            let _ = runner.run_logged(
                &shell(script),
                directory,
                directory,
                &path_only(),
                Duration::from_millis(300),
                &log,
                MIB,
            );
        }),
        ("a probe's wait_within", |directory, script| {
            let mut launch = super::launch("/bin/sh", "probe");
            launch.args(["-c", script]).current_dir(directory);
            let (mut child, recorded) = launch.spawn().unwrap();
            let _ = super::wait_within(&mut child, &recorded, Duration::from_millis(300), Duration::from_millis(5));
        }),
    ];
    for (name, run) in runs {
        for (script, outcome) in [("exec sleep 30", ": timed out and was stopped"), ("exit 3", ": exited with 3")] {
            let directory = tempfile::tempdir().unwrap();
            let directory = directory.path().canonicalize().unwrap();
            run(&directory, script);
            let line = recorded_in(&directory).unwrap_or_else(|| panic!("{name}: no start recorded"));
            assert!(line.ends_with(outcome), "{name}, {script}: {line}");
        }
    }
}
