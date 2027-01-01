//! Runs the Node extractor helper this package builds, for the built-in
//! TypeScript extractors (`typescript-public-api`, `effect-di`, `nestjs-di`, `nestjs-routes` and `prisma-schema`),
//! and states the rules it reads a package's manifest by for callers that
//! don't run it ([`manifest`]).
#![cfg_attr(
    test,
    allow(
        clippy::disallowed_methods,
        reason = "tests start their fixtures' programs directly; extractors start theirs through Context::tool"
    )
)]

use anyhow::{Result, ensure};
use projections_extractor_sdk::{Context, Diagnostic, Failed, Failure, fail, launch, parse_json, programs};
use serde_json::Value;
use std::path::Path;

/// Node.js, which runs the helper.
const NODE: &str = "node";

/// The built-ins whose helper loads packages installed in the checkout (the TypeScript compiler, the application's
/// framework). That runs repository code, so they need `--trust`.
pub const LOADS_INSTALLED_PACKAGES: [&str; 3] = ["typescript-public-api", "effect-di", "nestjs-di"];

/// The built-ins whose helper reads a package installed in the checkout without running its JavaScript: `prisma-schema`
/// loads only the project's Prisma schema engine, WebAssembly in V8's sandbox with no imports beyond building errors.
/// They get the checkout, and need no `--trust`.
pub const READS_INSTALLED_ENGINES: [&str; 1] = ["prisma-schema"];

/// The most bytes the helper reads as its request on stdin (`MAX_REQUEST_BYTES` in its `constants.ts`).
const HELPER_REQUEST_BYTES: usize = 2 * 1024 * 1024;

pub mod failure;
pub mod grouped;
pub mod manifest;
mod present;

#[cfg(test)]
use present::pattern_matches;
pub use present::present_inputs;

/// How to install the Node.js the TypeScript compiler extractors run: the project's own.
pub const INSTALL_NODE: &str = "install Node.js 20 or newer (https://nodejs.org/en/download), as the project's own build does";

/// Runs the Node helper shipped with Projections for the TypeScript compiler
/// extractors.
///
/// These extractors examine Node projects, so they use the project's own Node.js
/// (`node` on PATH, outside the repository) and, those that load the project's code, its own installed `typescript`
/// package, resolved from the repository checkout. Loading an installed package runs repository code, so those run only
/// with `--trust`. The helper's `PATH` holds only absolute directories outside the
/// repository, those of Node and of the Git it runs by name first ([`programs::confine`]). A built-in that only reads
/// files runs without a checkout, on a commit read from Git
/// objects too. The helper itself is one self-contained file that needs nothing else; Projections never installs
/// packages.
pub fn node_helper(cx: &Context) -> Result<Value> {
    node_helper_with(cx, cx.request())
}

/// [`node_helper`] with `request` in place of the context's own, for example one
/// whose declared inputs leave out what the revision lacks ([`present_inputs`]).
pub fn node_helper_with(cx: &Context, request: &Value) -> Result<Value> {
    node_helper_reading(cx, request, None)
}

/// [`node_helper_with`] reading only `only` of a grouped definition's `inputs.tsconfigs` (the helper's `--only`), with
/// the entry points the group gives it and the group's compiler: how a group that runs out of memory read together is
/// read one package at a time.
pub fn node_helper_reading(cx: &Context, request: &Value, only: Option<&str>) -> Result<Value> {
    let id = cx.extractor().to_owned();
    // A built-in that resolves the project's installed packages needs the checkout, which a commit read from Git objects
    // or a run under container isolation doesn't give: the helper says so for those. Loading them runs repository code,
    // so it's refused without --trust before Node starts. One that only reads files runs without either.
    let checkout = if LOADS_INSTALLED_PACKAGES.contains(&id.as_str()) {
        cx.require_trust()?;
        cx.checkout().ok()
    } else if READS_INSTALLED_ENGINES.contains(&id.as_str()) {
        cx.checkout().ok()
    } else {
        None
    };
    let source = Path::new(env!("CARGO_MANIFEST_DIR")).join("dist").join("extractor.mjs");
    let helper = cx.helper("helpers/node/extractor.mjs", source)?;
    if !helper.is_file() {
        return Err(fail(
            "This installation of Projections is missing its Node extractor helper: reinstall it, or build the helper in a source checkout",
            Some(Diagnostic::new(format!(
                "{id} requires the Node extractor helper shipped with Projections ({}); this distribution is incomplete. \
                 In a source checkout, build it with `npm run build --workspace @githubnext/projections-typescript-support`",
                helper.display()
            ))),
        ));
    }
    let mut argv = vec![helper.to_string_lossy().into_owned(), id];
    argv.extend(checkout.map(|checkout| checkout.to_string_lossy().into_owned()));
    if let Some(only) = only {
        argv.extend(["--only".to_owned(), only.to_owned()]);
    }
    let output = run_node(cx, request, argv, HELPER_NODE)?;
    let mut value = parse_json(&output.stdout)?;
    if let Some(object) = value.as_object_mut() {
        launch::adopt_reported(object);
    }
    Ok(value)
}

/// The Node.js releases the helper runs on, as its failures name them.
const HELPER_NODE: &str = "Node.js 20 or newer";

/// A built-in's own Node program, shipped with Projections as `installed` (built at `source` in a source checkout, with
/// `build` its build command), run as an extractor with the machine's Node.js, one of the releases `requires` names
/// (`Node.js 20.19 or newer`), which a missing Node's failure names too: `request` on stdin, and its extraction, whose
/// warnings are reported to `cx`, read from stdout. Interim, until the built-in's library publishes to npm
/// (.decisions/0102-built-ins-bundled-until-their-package-publishes.md): delete it with the built-in's bridge.
pub fn node_program(cx: &Context, installed: &str, source: std::path::PathBuf, build: &str, requires: &str) -> Result<Value> {
    let id = cx.extractor().to_owned();
    let program = cx.helper(installed, source)?;
    if !program.is_file() {
        return Err(fail(
            "This installation of Projections is missing a built-in's Node program: reinstall it, or build the program in a source checkout",
            Some(Diagnostic::new(format!(
                "{id} runs the Node program shipped with Projections ({}); this distribution is incomplete. In a source checkout, build it with `{build}`",
                program.display()
            ))),
        ));
    }
    // The program writes its extraction to stdout, which this reads: the request's result file is this process's own.
    let mut request = cx.request().clone();
    if let Some(fields) = request.as_object_mut() {
        fields.remove("result");
    }
    let output = run_node(cx, &request, vec![program.to_string_lossy().into_owned()], requires)?;
    let mut value = parse_json(&output.stdout)?;
    if let Some(object) = value.as_object_mut() {
        for warning in projections_extractor_sdk::take_warnings(object) {
            cx.warn(warning);
        }
        launch::adopt_reported(object);
    }
    Ok(value)
}

/// Runs `argv` (a script and its arguments) with the machine's Node.js, found outside the repository, `request` on stdin.
/// Node and the Git it runs by name to list a checkout or read a commit from Git objects are its only `PATH`, and it runs
/// in the project's directory, or the run's temporary directory when the revision has none on disk. `requires` names the
/// Node.js releases it runs on, for the failure when Node isn't found.
fn run_node(cx: &Context, request: &Value, script: Vec<String>, requires: &str) -> Result<projections_extractor_sdk::Output> {
    let id = cx.extractor().to_owned();
    let mut environment = cx.environment(&cx.granted()?);
    let confined = programs::confine(cx, &mut environment, &[NODE, programs::GIT])?;
    // The program reports what it started (its Git) beside its extraction or failure report when this extractor does.
    if launch::reporting() {
        environment.insert(launch::REPORT_STARTED.to_owned(), "1".to_owned());
    }
    let Some(node) = confined.found(NODE) else {
        return Err(fail(
            format!("Node.js isn't on PATH: install {requires}, as the project's own build does"),
            Some(Diagnostic::new(format!(
                "{id} examines a Node project with the machine's {requires}, \
                 which was not found on PATH outside the repository. Install Node.js as the project's own build does"
            ))),
        ));
    };
    let request = serde_json::to_string(request)?;
    ensure!(request.len() <= HELPER_REQUEST_BYTES, "Extractor request exceeds 2 MiB");
    let mut argv = Vec::new();
    // A definition that sets Node's heap itself (NODE_OPTIONS in execution.environment) keeps it.
    let options = environment.get("NODE_OPTIONS").cloned().unwrap_or_default();
    if !sets_heap(&options)
        && let Some(heap) = heap_mib(total_memory_mib())
    {
        argv.push(format!("--max-old-space-size={heap}"));
    }
    argv.extend(script);
    // A commit read from Git objects has no directory on disk: the program, which reads it through the request, runs in
    // the run's temporary directory instead of the project's.
    let directory = cx
        .directory()
        .filter(|directory| directory.is_dir())
        .map_or_else(std::env::temp_dir, Path::to_path_buf);
    cx.tool(node.to_string_lossy())
        .args(argv)
        .dir(directory)
        .stdin(request)
        .env_clear()
        .envs(environment)
        .skip_trust_check()
        .run_reporting()
        .map_err(out_of_memory)
}

/// The heap Node may grow the helper's to, in MiB, for a machine (or container) with `total` MiB of memory: three
/// tenths of it, at most 8 GiB, so a large program (a monorepo's packages read together) has room. A sweep runs two
/// extractions at once by default, which together may then take three fifths, leaving the rest to the system. None
/// where that is no more than Node's own default (about 2 GiB on a 64-bit machine with enough memory), or the memory
/// isn't known.
fn heap_mib(total: Option<u64>) -> Option<u64> {
    let heap = (total? * 3 / 10).min(8 * 1024);
    (heap > 2 * 1024).then_some(heap)
}

/// The memory this process may use, in MiB: the machine's, and on Linux at most its control group's limit.
fn total_memory_mib() -> Option<u64> {
    #[cfg(target_os = "linux")]
    {
        let machine = std::fs::read_to_string("/proc/meminfo").ok().and_then(|text| {
            let line = text.lines().find(|line| line.starts_with("MemTotal:"))?;
            line.split_whitespace().nth(1)?.parse::<u64>().ok().map(|kib| kib / 1024)
        });
        let limit = cgroup_limit_mib(|path| std::fs::read_to_string(path).ok());
        match (machine, limit) {
            (Some(machine), Some(limit)) => Some(machine.min(limit)),
            (machine, limit) => machine.or(limit),
        }
    }
    #[cfg(target_os = "macos")]
    {
        let output = projections_extractor_sdk::launch::launch("/usr/sbin/sysctl", Some("Reading the machine's memory"))
            .args(["-n", "hw.memsize"])
            .output()
            .ok()?;
        String::from_utf8(output.stdout)
            .ok()?
            .trim()
            .parse::<u64>()
            .ok()
            .map(|bytes| bytes / (1024 * 1024))
    }
    #[cfg(not(any(target_os = "linux", target_os = "macos")))]
    {
        None
    }
}

/// Whether `NODE_OPTIONS` sets Node's heap itself, in either spelling Node accepts.
fn sets_heap(options: &str) -> bool {
    options.replace('_', "-").contains("--max-old-space-size")
}

/// The tightest memory limit, in MiB, of the control groups `/proc/self/cgroup` lists this process in and of their
/// ancestors, read through `read`: a service's limit can be on its own group while the root's is `max`. A group whose
/// directory isn't under the mount (a container without its own cgroup namespace) is passed over, and the mount root,
/// the container's own group then, still counts.
#[cfg_attr(not(target_os = "linux"), allow(dead_code))]
fn cgroup_limit_mib(read: impl Fn(&str) -> Option<String>) -> Option<u64> {
    let groups = read("/proc/self/cgroup")?;
    let mut limits = Vec::new();
    for line in groups.lines() {
        let mut fields = line.splitn(3, ':');
        let (Some(_), Some(controllers), Some(path)) = (fields.next(), fields.next(), fields.next()) else {
            continue;
        };
        let (mount, file) = if controllers.is_empty() {
            ("/sys/fs/cgroup", "memory.max")
        } else if controllers.split(',').any(|controller| controller == "memory") {
            ("/sys/fs/cgroup/memory", "memory.limit_in_bytes")
        } else {
            continue;
        };
        let mut directory = mount.to_owned();
        let mut read_limit = |directory: &str| {
            if let Some(bytes) = read(&format!("{directory}/{file}")).and_then(|text| text.trim().parse::<u64>().ok()) {
                limits.push(bytes / (1024 * 1024));
            }
        };
        read_limit(&directory);
        for segment in path.split('/').filter(|segment| !segment.is_empty()) {
            directory = format!("{directory}/{segment}");
            read_limit(&directory);
        }
    }
    limits.into_iter().min()
}

/// A helper that ran out of heap: what makes the program smaller or gives Node more. Callers that can make the program
/// smaller themselves, as a grouped extraction can by reading one package at a time, recognise it with
/// [`is_out_of_memory`].
#[derive(Debug)]
pub struct OutOfMemory;

/// The summary of a helper that ran out of heap, whose [`OutOfMemory`] says what to do in full.
pub const OUT_OF_MEMORY: &str =
    "The TypeScript program ran out of memory: select a smaller tsconfig or name its entry points, or give Node more memory";

impl std::fmt::Display for OutOfMemory {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(
            "Node.js reached its heap limit loading and checking it. \
             Select a tsconfig that includes only this package's sources (inputs.tsconfig), or name its entry points \
             (inputs.entrypoints) so the program holds only what they import. Or give Node more memory: set NODE_OPTIONS \
             to --max-old-space-size=<MiB> and list NODE_OPTIONS in the definition's execution.environment",
        )
    }
}

impl std::error::Error for OutOfMemory {}

/// Whether an extraction failed because the helper ran out of heap ([`OutOfMemory`]).
pub fn is_out_of_memory(error: &anyhow::Error) -> bool {
    error.downcast_ref::<OutOfMemory>().is_some()
}

/// Node stops a helper that runs out of heap with an abort and a garbage collector trace, which reads like a crash: the
/// error says it ran out of memory instead, and what makes the program smaller or gives Node more.
fn out_of_memory(error: anyhow::Error) -> anyhow::Error {
    let heap = error.chain().filter_map(|cause| cause.downcast_ref::<Failure>()).any(|failure| {
        let stderr = String::from_utf8_lossy(&failure.stderr);
        stderr.contains("JavaScript heap out of memory") || stderr.contains("Reached heap limit")
    });
    if !heap {
        return error;
    }
    // Reported as a failure, its summary the built-in's words, and still found as one that ran out of heap.
    anyhow::Error::new(OutOfMemory).context(Failed {
        summary: OUT_OF_MEMORY.to_owned(),
        first: None,
        words: Vec::new(),
    })
}

#[cfg(test)]
mod tests;
