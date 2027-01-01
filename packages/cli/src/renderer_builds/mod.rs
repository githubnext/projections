//! Custom renderer builds in the CLI service: a saved renderer source reaches
//! the views that show its projection without a separate `npm run watch`. The
//! service runs the renderer package's `watch` script (once, rebuilding on
//! every save), else its `build` (once per save), reads its output for the
//! build's state (building, built or failed, with the error), and keeps the
//! output for the surfaces that show it: VS Code's task terminal and Problems
//! (`rendererBuilds` notifications over stdio), the viewer's status line and
//! the agent (`GET /api/renderer-builds`). A build is repository code: nothing
//! runs without trust (`--trust`). A view says when it shows a projection
//! (`opened`), when its renderer's sources were saved (`saved`) or may have
//! changed (`changed`), and when it no longer shows it (`closed`), which stops
//! a watcher. The model follows `packages/integrations/vscode/src/renderer-build-model.ts`.
//!
//! Whether a view's projection needs a build comes from a bounded scan of its renderer's sources (`sources.rs`): only
//! two complete scans that agree say nothing changed. Opening a projection whose sources couldn't all be scanned builds
//! it; a `changed` event that can't tell (both scans incomplete and alike) doesn't rebuild, since the build's own output
//! sends one, but says so in the build's output. A successful build saves the scan it built from (`record.rs`), so
//! showing the projection again, in this service or a later one, builds only if the sources differ.

mod constants;
mod once;
mod output;
mod process;
mod record;
mod run;
mod sources;

use std::{
    collections::{HashMap, HashSet, VecDeque},
    path::PathBuf,
    sync::{
        Arc, LazyLock, Mutex,
        atomic::{AtomicU64, Ordering},
    },
    time::SystemTime,
};

use serde_json::{Value, json};
use tokio::sync::watch;

use constants::{MAX_LINE, MAX_LINES, MAX_SCANNED_ENTRIES, RECORDS_DIRECTORY};
pub use once::{build_once, current as output_current};
pub use output::read_build_line;
use process::kill;
use record::Record;
pub use sources::Plan;
use sources::plan_sources;
use sources::{Coverage, Difference, Scan, bundle_scan, scan};
pub use sources::{build_script, renderer_package, renderer_plan, renderer_sources};

/// A build's state: `untrusted` (nothing runs), then building, built or failed.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Phase {
    Untrusted,
    #[default]
    Building,
    Built,
    Failed,
}

impl Phase {
    pub fn name(self) -> &'static str {
        match self {
            Phase::Untrusted => "untrusted",
            Phase::Building => "building",
            Phase::Built => "built",
            Phase::Failed => "failed",
        }
    }
}

#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct BuildState {
    pub phase: Phase,
    /// Why it failed: the build's first error line, or why it couldn't start.
    pub error: Option<String>,
    /// The script it runs: `watch` or `build`.
    pub script: Option<String>,
    /// The renderer package, repository-relative.
    pub package: Option<String>,
    /// The error names its file and position (esbuild's `file:line:column: ERROR:`).
    pub located: bool,
    /// Its script started: a build that fails without starting had nothing to build with (its dependencies aren't
    /// installed, or npm didn't start).
    pub started: bool,
}

impl BuildState {
    fn json(&self) -> Value {
        json!({"phase": self.phase.name(), "error": self.error, "script": self.script,
            "package": self.package, "located": self.located, "started": self.started})
    }

    /// Whether the viewer's page tells its reader about this build, its renderer package having a bundle (`bundled`)
    /// or not. A build that failed without starting, beside a bundle, tells them nothing: there was nothing to rebuild
    /// with (a committed renderer in a checkout without its dependencies), and the bundle is the renderer as it was
    /// committed, not a stale one. Only a rebuild that ran and failed is news to a reader; without a bundle the page
    /// has nothing to show, so it says the renderer didn't build either way. The agent hears about every build.
    pub fn shown_to_reader(&self, bundled: bool) -> bool {
        !(self.phase == Phase::Failed && !self.started && bundled)
    }
}

struct Build {
    state: BuildState,
    /// Output lines, by their sequence number.
    lines: VecDeque<(u64, String)>,
    /// Each start of its script counts a run; a view's terminal shows one run.
    run: u64,
    /// The current run's process, unique in this process's services (a reopened projection's runs count from 1 again): a
    /// callback from an earlier process, even one with the same run number, changes nothing.
    id: u64,
    pid: Option<u32>,
    /// The `build` script runs once per save: a save while it runs runs it again after.
    again: bool,
    /// The last run's exit code, once it ended.
    exit: Option<i32>,
    /// The sources as they were when it last built, or last heard of a change, for `changed`.
    sources: Scan,
    /// The renderer's sources, repository-relative, for a watcher's rescans.
    paths: Vec<String>,
    /// What builds it, and where it writes.
    plan: Plan,
    /// The definition a queued rebuild runs with, as it was when the rebuild was asked for.
    pending: Option<Value>,
    /// The sources as the current run's build read them: saved as its record once it builds.
    inputs: Option<Scan>,
    /// The current run's claim on its package's record (`record.rs`), which its success publishes.
    claim: Option<String>,
    /// The current run said it can't tell whether its sources changed: it says so once.
    unknown_told: bool,
}

impl Build {
    fn new(sources: Scan, paths: Vec<String>, plan: Plan) -> Self {
        Self {
            plan,
            pending: None,
            state: BuildState::default(),
            lines: VecDeque::new(),
            run: 0,
            id: 0,
            pid: None,
            again: false,
            exit: None,
            sources,
            paths,
            inputs: None,
            claim: None,
            unknown_told: false,
        }
    }
}

/// The renderer builds of one repository's service.
pub struct RendererBuilds {
    root: PathBuf,
    trust: bool,
    /// Where each renderer's last successful build's inputs are saved (`record.rs`), if there's a per-user cache.
    records: Option<PathBuf>,
    /// The most entries a scan of a renderer's sources visits.
    scan_limit: usize,
    /// How long a `build.command` may run before it's stopped: [`constants::COMMAND_TIMEOUT`], shorter in a test.
    command_timeout: std::time::Duration,
    builds: Mutex<HashMap<String, Build>>,
    /// The projections whose build had failed when it was stopped: showing one again builds it again.
    failed: Mutex<HashSet<String>>,
    /// The latest output line's sequence number; bumped on every change.
    sequence: watch::Sender<u64>,
    /// Held while a run's state changes with its record: a claim, an output line's transition, a publication.
    transitions: Mutex<()>,
}

impl RendererBuilds {
    pub fn new(root: PathBuf, trust: bool) -> Arc<Self> {
        let records = crate::cache::base().ok().map(|base| base.join(RECORDS_DIRECTORY));
        Self::with_records(root, trust, records, MAX_SCANNED_ENTRIES)
    }

    /// Renderer builds that save their records in `records`, scanning at most `scan_limit` entries.
    pub(crate) fn with_records(root: PathBuf, trust: bool, records: Option<PathBuf>, scan_limit: usize) -> Arc<Self> {
        Arc::new(Self {
            root,
            trust,
            records,
            scan_limit,
            command_timeout: constants::COMMAND_TIMEOUT,
            builds: Mutex::new(HashMap::new()),
            failed: Mutex::new(HashSet::new()),
            sequence: watch::Sender::new(0),
            transitions: Mutex::new(()),
        })
    }

    /// `builds` whose `build.command` is stopped after `timeout` rather than [`constants::COMMAND_TIMEOUT`].
    #[cfg(test)]
    fn with_command_timeout(builds: Arc<Self>, timeout: std::time::Duration) -> Arc<Self> {
        let mut builds = Arc::into_inner(builds).expect("renderer builds not yet shared");
        builds.command_timeout = timeout;
        Arc::new(builds)
    }

    fn bump(&self) -> u64 {
        let mut next = 0;
        self.sequence.send_modify(|sequence| {
            *sequence += 1;
            next = *sequence;
        });
        next
    }

    /// A subscription that changes with every build change.
    pub fn subscribe(&self) -> watch::Receiver<u64> {
        self.sequence.subscribe()
    }

    /// A view's event for a projection: `opened`, `saved`, `changed` or `closed`.
    pub fn event(self: &Arc<Self>, projection: &str, definition: &Value, event: &str) -> Result<(), String> {
        let Some(plan) = renderer_plan(&self.root, definition) else {
            if event == "closed" {
                self.stop(projection);
            }
            return Ok(());
        };
        let sources = plan_sources(definition, &plan);
        let (running, failed) = {
            let builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
            let build = builds.get(projection);
            (
                build.map(|build| (build.pid.is_some(), build.state.script.clone(), build.sources.clone())),
                build.is_some_and(|build| build.run > 0 && build.state.phase == Phase::Failed),
            )
        };
        match event {
            "closed" => self.stop(projection),
            "opened" => {
                // Its last build failed, here or before a view stopped it: what failed it (its dependencies, say) may
                // be fixed now, outside the sources a watcher watches, so it builds again, a failed watcher restarted.
                let failed = self.failed.lock().unwrap_or_else(|e| e.into_inner()).remove(projection) || failed;
                if running.is_some_and(|(alive, ..)| alive) {
                    if failed {
                        self.restart(projection, definition, &plan);
                    }
                    return Ok(());
                }
                let now = self.scan(&sources, &plan);
                if failed || !self.current(&plan, &now) {
                    self.start(projection, definition, &plan);
                } else {
                    self.remember(projection, now, sources, plan);
                }
            }
            "saved" | "changed" => {
                let now = self.scan(&sources, &plan);
                if event == "changed" {
                    let Some((alive, script, before)) = &running else {
                        self.remember(projection, now, sources, plan);
                        return Ok(());
                    };
                    match before.compare(&now) {
                        Difference::Same => return Ok(()),
                        // Rebuilding on every change it can't rule out would rebuild on the build's own output, again
                        // and again. A running watcher sees its sources itself; a build says it can't tell.
                        Difference::Unknown => {
                            if !(*alive && script.as_deref() == Some("watch")) {
                                self.tell_unknown(projection, &now);
                            }
                            return Ok(());
                        }
                        Difference::Changed => {}
                    }
                }
                match running {
                    // A watcher rebuilds on its own; a build runs again once it ends.
                    Some((true, script, _)) => {
                        let mut builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
                        if let Some(build) = builds.get_mut(projection) {
                            build.sources = now;
                            if script.as_deref() == Some("build") {
                                build.again = true;
                                build.pending = Some(definition.clone());
                            }
                        }
                    }
                    _ => self.start(projection, definition, &plan),
                }
            }
            other => {
                return Err(format!(
                    "Unknown renderer build event {other}: use opened, saved, changed or closed"
                ));
            }
        }
        Ok(())
    }

    /// Scans a renderer's sources, less the output its build writes.
    fn scan(&self, sources: &[String], plan: &Plan) -> Scan {
        scan(&self.root, sources, std::slice::from_ref(&plan.output), self.scan_limit)
    }

    /// Whether a renderer package's bundle was built from its sources as `now` scanned them: its last successful
    /// build's record says so and the bundle is still the one it left, or, before any build has written one, no source is
    /// newer than the bundle. A scan that didn't see everything
    /// never says so.
    fn current(&self, plan: &Plan, now: &Scan) -> bool {
        if !now.complete() {
            return false;
        }
        let directory = self.root.join(&plan.package);
        match self.records.as_deref().and_then(|records| record::read(records, &directory)) {
            Some(Record::Built { sources, bundle }) => {
                sources == now.digest && self.bundle_digest(&plan.output).is_some_and(|now| now == bundle)
            }
            // A run started writing the bundle and didn't succeed: whatever the bundle's time, it isn't current.
            Some(Record::Unfinished) => false,
            None => now.newest <= bundle_modified(&self.root.join(&plan.output)),
        }
    }

    /// Records the sources as they are, for a later `changed`, without building.
    fn remember(&self, projection: &str, now: Scan, paths: Vec<String>, plan: Plan) {
        let mut builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
        match builds.get_mut(projection) {
            Some(build) => build.sources = now,
            None => {
                builds.insert(projection.to_owned(), Build::new(now, paths, plan));
            }
        }
    }

    /// Says, once a run, that a change may have been missed: the sources couldn't all be scanned.
    fn tell_unknown(&self, projection: &str, now: &Scan) {
        let reason = match &now.coverage {
            Coverage::Complete => return,
            Coverage::Incomplete => format!("they have more than {} files and folders", self.scan_limit),
            Coverage::Failed(error) => error.clone(),
        };
        let id = {
            let mut builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
            let Some(build) = builds.get_mut(projection).filter(|build| build.run > 0 && !build.unknown_told) else {
                return;
            };
            build.unknown_told = true;
            build.id
        };
        self.note(
            projection,
            id,
            &format!(
                "Can't tell whether the renderer's sources changed ({reason}): open the projection again or save a source in VS Code to rebuild, or declare narrower renderer.sources."
            ),
        );
    }

    /// Claims a renderer package's record for a run that is about to write its bundle: until the run succeeds, the
    /// bundle isn't current. A record that can't be claimed leaves the run nothing to publish, and says why.
    fn claim_record(&self, projection: &str, id: u64, package: &str) -> std::io::Result<()> {
        let Some(records) = &self.records else {
            return Ok(());
        };
        let claim = record::claim(records, &self.root.join(package), &writer_name(id));
        let mut builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(build) = builds.get_mut(projection).filter(|build| build.id == id) {
            build.claim = claim.as_ref().ok().cloned();
        }
        claim.map(|_| ())
    }

    /// Marks a new run's process as writing its package's bundle, until the returned writer is dropped, and claims
    /// the package's record for it. Unless both succeed it mustn't start: another build could publish what it writes.
    fn prepare_writing(&self, projection: &str, id: u64, package: &str) -> Result<Option<record::Writer>, String> {
        let Some(records) = &self.records else {
            return Ok(None);
        };
        let failed = |error: std::io::Error| format!("Couldn't record that it's building in {}: {error}", records.display());
        let writer = record::writer(records, &self.root.join(package), &writer_name(id)).map_err(failed)?;
        self.claim_record(projection, id, package).map_err(failed)?;
        Ok(Some(writer))
    }

    /// Publishes the inputs of a run that built as the renderer's record, if they were scanned completely and the run
    /// still owns the record.
    fn save_record(&self, projection: &str, id: u64) {
        let Some(records) = &self.records else {
            return;
        };
        let saved = {
            let builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
            builds
                .get(projection)
                .filter(|build| build.id == id)
                .and_then(|build| Some((build.inputs.clone()?, build.plan.clone(), build.claim.clone()?)))
        };
        let Some((inputs, plan, claim)) = saved.filter(|(inputs, ..)| inputs.complete()) else {
            return;
        };
        let package = plan.package;
        if let Some(bundle) = self.bundle_digest(&plan.output) {
            // A record that can't be saved stays unfinished: the next view builds again.
            let _ = record::publish(records, &self.root.join(&package), &claim, &inputs.digest, &bundle);
        }
    }

    /// The digest of a complete scan of a renderer's output directory's contents (repository-relative), if it has its
    /// entry point: an empty or missing output is no renderer to show.
    fn bundle_digest(&self, output: &str) -> Option<String> {
        bundle_modified(&self.root.join(output))?;
        Some(bundle_scan(&self.root, &[output.to_owned()], self.scan_limit))
            .filter(Scan::complete)
            .map(|scan| scan.digest)
    }

    /// The renderer package a run builds.
    fn package(&self, projection: &str, id: u64) -> Option<String> {
        let builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
        builds
            .get(projection)
            .filter(|build| build.id == id)
            .and_then(|build| build.state.package.clone())
    }

    /// A watcher started building again: what it reads now is what it builds from. A one-shot build keeps the sources
    /// it started with, whatever stages its output reports.
    fn rescan_inputs(&self, projection: &str, id: u64) {
        let paths = {
            let builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
            builds
                .get(projection)
                .filter(|build| build.id == id)
                .map(|build| (build.paths.clone(), build.plan.clone()))
        };
        let Some((paths, plan)) = paths else {
            return;
        };
        let inputs = self.scan(&paths, &plan);
        let mut builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
        if let Some(build) = builds.get_mut(projection).filter(|build| build.id == id) {
            build.inputs = Some(inputs);
        }
    }

    fn set(&self, projection: &str, state: BuildState) {
        {
            let mut builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
            if let Some(build) = builds.get_mut(projection) {
                build.state = state;
            }
        }
        self.bump();
    }

    /// Stops a running build and starts it again. Its queued rebuild goes with it, in the same lock, so the stopped run's
    /// end, should it come before `start` takes the run, starts nothing; after, the run is no longer its own.
    fn restart(self: &Arc<Self>, projection: &str, definition: &Value, plan: &Plan) {
        let pid = {
            let mut builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
            builds.get_mut(projection).and_then(|build| {
                build.again = false;
                build.pid.take()
            })
        };
        if let Some(pid) = pid {
            kill(pid);
        }
        self.start(projection, definition, plan);
    }

    /// Stops a projection's build and forgets it, but for whether it had failed.
    pub fn stop(&self, projection: &str) {
        let pid = {
            let mut builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
            let build = builds.remove(projection);
            if build
                .as_ref()
                .is_some_and(|build| build.run > 0 && build.state.phase == Phase::Failed)
            {
                self.failed.lock().unwrap_or_else(|e| e.into_inner()).insert(projection.to_owned());
            }
            build.and_then(|build| build.pid)
        };
        if let Some(pid) = pid {
            kill(pid);
        }
        self.bump();
    }

    /// Stops every build, as the service closes.
    pub fn stop_all(&self) {
        let pids: Vec<u32> = {
            let mut builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
            builds.drain().filter_map(|(_, build)| build.pid).collect()
        };
        for pid in pids {
            kill(pid);
        }
        self.bump();
    }

    /// Every build's state and run, and its output lines after `since`:
    /// `{sequence, builds: [{projection, phase, error, script, package, located, run, running, exit, lines}]}`.
    pub fn snapshot(&self, since: u64) -> Value {
        let sequence = *self.sequence.borrow();
        let builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
        let mut list: Vec<Value> = builds
            .iter()
            .filter(|(_, build)| build.run > 0)
            .map(|(projection, build)| {
                let mut value = build.state.json();
                value["projection"] = json!(projection);
                value["run"] = json!(build.run);
                value["running"] = json!(build.pid.is_some());
                value["exit"] = json!(build.exit);
                value["lines"] = json!(
                    build
                        .lines
                        .iter()
                        .filter(|(at, _)| *at > since)
                        .map(|(_, line)| line.as_str())
                        .collect::<Vec<_>>()
                );
                value
            })
            .collect();
        list.sort_by(|a, b| a["projection"].as_str().cmp(&b["projection"].as_str()));
        json!({"sequence": sequence, "builds": list})
    }

    /// Whether a projection's renderer package has a committed bundle to show, whatever its last build did. A package
    /// whose `renderer.json` builds it (`build`) has none: what it shows is only ever its latest build.
    pub fn bundled(&self, projection: &str) -> bool {
        let builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
        builds
            .get(projection)
            .filter(|build| build.run > 0 && build.plan.command.is_none())
            .is_some_and(|build| bundle_modified(&self.root.join(&build.plan.output)).is_some())
    }

    /// Why a projection's renderer output mustn't be shown now, if it mustn't: a package that builds it (`build`) shows
    /// only a build that succeeded, never what an earlier build left while a new one runs or after one failed.
    pub fn unavailable(&self, projection: &str) -> Option<String> {
        let builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
        let build = builds
            .get(projection)
            .filter(|build| build.run > 0 && build.plan.command.is_some())?;
        let command = build.plan.display("build");
        // A command can say it built before it ends (a multi-stage build): until its process ends, it's building.
        match (build.pid.is_some(), build.state.phase) {
            (true, _) | (_, Phase::Building) => Some(format!("The renderer is building (`{command}`)")),
            (_, Phase::Failed) => Some(format!(
                "The renderer didn't build (`{command}`): {}",
                build.state.error.as_deref().unwrap_or("it failed")
            )),
            (_, Phase::Untrusted) => Some(format!("The renderer builds with `{command}`, which runs only with trust")),
            (_, Phase::Built) => None,
        }
    }

    /// One projection's build state, if it has built.
    pub fn state(&self, projection: &str) -> Option<BuildState> {
        let builds = self.builds.lock().unwrap_or_else(|e| e.into_inner());
        builds
            .get(projection)
            .filter(|build| build.run > 0)
            .map(|build| build.state.clone())
    }
}

/// The processes every service in this process started, for each run's [`Build::id`].
static STARTS: AtomicU64 = AtomicU64::new(0);

/// A new run's [`Build::id`].
fn next_id() -> u64 {
    STARTS.fetch_add(1, Ordering::Relaxed) + 1
}

/// A run's process among its package's writers, across services: this process (a random token, so a later process
/// with the same id never takes over a file whose build may still run) and the run's id.
fn writer_name(id: u64) -> String {
    static PROCESS: LazyLock<String> = LazyLock::new(|| uuid::Uuid::new_v4().simple().to_string());
    format!("{}-{id}", *PROCESS)
}

/// When a renderer's output directory was last written, if it has its `index.html`.
fn bundle_modified(output: &std::path::Path) -> Option<SystemTime> {
    std::fs::metadata(output.join("index.html"))
        .and_then(|metadata| metadata.modified())
        .ok()
}

impl Drop for RendererBuilds {
    fn drop(&mut self) {
        self.stop_all();
    }
}

#[cfg(test)]
mod tests;
