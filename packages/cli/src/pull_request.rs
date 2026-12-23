use crate::{
    artifact, network,
    runtime::{DefinitionSource, Runner},
};
use anyhow::{Context, Result, ensure};
use regex::Regex;
use serde_json::{Value, json};
use std::{
    collections::{BTreeMap, BTreeSet},
    fs,
    path::Path,
    sync::{
        Arc, Mutex,
        atomic::{AtomicBool, Ordering},
    },
    thread,
    time::Duration,
};

/// The length of a commit ID in a SHA-256 repository (a SHA-1 one has 40 characters).
const SHA256_HEX_LENGTH: usize = 64;

/// How long one `gh` or `git fetch` of a pull request's acquisition may run.
const ACQUISITION_TIMEOUT_MS: u64 = 30_000;

/// What `pr` reads definitions from, for messages that say where it looked.
const COMMITTED_ONLY: &str = "projections pr reads only the definitions committed at the pull request's merge base and head, never a local checkout's working tree: commit a projection's definition to the base branch to review pull requests with it";

pub fn review(repository: &str, number: u64, host: &str, cache: Option<&Path>, ids: &[String], cancel: Arc<AtomicBool>) -> Result<Value> {
    ensure!(
        Regex::new(r"^[a-zA-Z0-9][a-zA-Z0-9-]{0,99}/[a-zA-Z0-9._-]{1,100}$")?.is_match(repository)
            && ![".", ".."].contains(&repository.split('/').nth(1).unwrap_or(""))
            && number > 0
            && number <= 9_007_199_254_740_991,
        "PR requires owner/name and positive number"
    );
    ensure!(
        host.len() <= 253 && Regex::new(r"^[a-zA-Z0-9]+(?:[.-][a-zA-Z0-9]+)+$")?.is_match(host),
        "Invalid GitHub host"
    );
    let parent = projections_extractor_sdk::canonical(cache.unwrap_or(&std::env::temp_dir()))?;
    let temporary = tempfile::Builder::new().prefix("projections-pr-").tempdir_in(&parent)?;
    let mut acquisition = Runner::new(parent.clone(), false);
    acquisition.cancel = cancel;
    let mut environment = github_environment(&acquisition, &[])?;
    for (key, value) in [
        ("GIT_CONFIG_NOSYSTEM", "1"),
        ("GIT_CONFIG_GLOBAL", "/dev/null"),
        ("GIT_TERMINAL_PROMPT", "0"),
        ("GIT_NO_REPLACE_OBJECTS", "1"),
    ] {
        environment.insert(key.into(), value.into());
    }
    // The acquisition's time limit covers reading the metadata too.
    let start = std::time::Instant::now();
    let endpoint = format!("repos/{repository}/pulls/{number}");
    let permit = network::allow(
        &acquisition,
        network::Basis::Command("pr"),
        format!("reading pull request #{number} of {repository} from {host} with gh"),
    )?;
    let metadata = artifact::parse(&gh(
        &acquisition,
        &permit,
        &["api", "--hostname", host, &endpoint],
        &parent,
        &environment,
    )?)?;
    let expected = format!("https://{host}/{repository}/pull/{number}");
    ensure!(
        metadata["html_url"].as_str().is_some_and(|url| url.eq_ignore_ascii_case(&expected))
            && metadata["base"]["repo"]["full_name"]
                .as_str()
                .is_some_and(|name| name.eq_ignore_ascii_case(repository)),
        "PR metadata differs from requested target"
    );
    let base = metadata["base"]["sha"].as_str().context("Missing base SHA")?;
    let head = metadata["head"]["sha"].as_str().context("Missing head SHA")?;
    let sha = Regex::new(r"^(?:[a-f0-9]{40}|[a-f0-9]{64})$")?;
    // Both commits are in the repository's object format, which the cache takes.
    ensure!(
        sha.is_match(base) && sha.is_match(head) && base.len() == head.len(),
        "PR requires immutable commits"
    );
    ensure!(
        metadata["base"]["repo"]["id"].as_u64().is_some() && metadata["head"]["repo"]["id"].as_u64().is_some(),
        "PR requires immutable repository identities"
    );
    // A SHA-256 repository's commit IDs are 64 characters; fetching them into a SHA-1 cache fails.
    let object_format = if base.len() == SHA256_HEX_LENGTH { "sha256" } else { "sha1" };
    // Initialize before monitoring: `git init` briefly creates a probe symlink to test
    // filesystem support, which the cache monitor would otherwise reject as unsafe.
    Runner::new(temporary.path().to_owned(), false).git_text(
        &parent,
        &[
            "init",
            "--bare",
            "--template=",
            "--quiet",
            &format!("--object-format={object_format}"),
            temporary.path().to_str().context("NonUTF8 cache")?,
        ],
    )?;
    cache_size(temporary.path())?;
    let active = Arc::new(AtomicBool::new(true));
    let monitor_active = active.clone();
    let cancel = acquisition.cancel.clone();
    let reason = Arc::new(Mutex::new(None::<String>));
    let monitor_reason = reason.clone();
    let monitored = temporary.path().to_owned();
    let monitor = thread::spawn(move || {
        while monitor_active.load(Ordering::SeqCst) {
            let failure = if start.elapsed() > Duration::from_secs(60) {
                Some("PR acquisition timed out after60000ms".to_owned())
            } else {
                cache_size(&monitored).err().map(|error| format!("{error:#}"))
            };
            if let Some(failure) = failure {
                *monitor_reason.lock().expect("PR monitor lock") = Some(failure);
                cancel.store(true, Ordering::SeqCst);
                break;
            }
            thread::sleep(Duration::from_millis(100));
        }
    });
    let result = (|| -> Result<Value> {
        let mut runner = Runner::new(temporary.path().to_owned(), false);
        runner.cancel = acquisition.cancel.clone();
        let remote = format!("https://{host}/{repository}.git");
        let base_ref = format!("{base}:refs/projections/base");
        let head_ref = format!("{head}:refs/projections/head");
        let permit = network::allow(
            &acquisition,
            network::Basis::Command("pr"),
            format!("fetching pull request #{number}'s base and head commits from {remote}"),
        )?;
        network::git_fetch(
            &acquisition,
            &permit,
            &[
                "--no-pager",
                "--git-dir",
                temporary.path().to_str().unwrap(),
                "-c",
                "core.hooksPath=/dev/null",
                "-c",
                "credential.helper=",
                "-c",
                "credential.helper=!gh auth git-credential",
                "-c",
                "protocol.file.allow=never",
                "-c",
                "protocol.ext.allow=never",
                "-c",
                "fetch.fsckObjects=true",
            ],
            &[
                "--no-tags",
                "--no-recurse-submodules",
                "--no-write-fetch-head",
                "--no-auto-maintenance",
                &remote,
                &base_ref,
                &head_ref,
            ],
            temporary.path(),
            &environment,
            ACQUISITION_TIMEOUT_MS,
        )?;
        cache_size(temporary.path())?;
        ensure!(
            runner.resolve(temporary.path(), "refs/projections/base")? == base
                && runner.resolve(temporary.path(), "refs/projections/head")? == head,
            "Fetched PR commits differ from immutable metadata"
        );
        let merge_base = runner.git_text(temporary.path(), &["merge-base", base, head])?;
        ensure!(sha.is_match(&merge_base), "Invalid merge base");
        active.store(false, Ordering::SeqCst);
        // With projections named, a revision whose definitions can't be read is the comparison's to report: one that
        // only the merge base defines can still be compared.
        let definitions = match definitions(&runner, &[&merge_base, head]) {
            Ok(definitions) => Some(definitions),
            Err(_) if !ids.is_empty() => None,
            Err(error) => return Err(error),
        };
        if let Some(definitions) = definitions.as_ref().filter(|_| ids.is_empty()) {
            ensure!(
                !definitions.valid.is_empty(),
                "{}",
                nothing_to_compare(definitions, &merge_base, head)
            );
        }
        let mut comparisons = runner.compare_all(&merge_base, head, ids, DefinitionSource::Base)?;
        if let Some(definitions) = &definitions {
            explain_undefined(&mut comparisons, definitions, &merge_base, head);
        }
        // Projections whose definition or component code the PR changes are
        // called out; the comparison still uses the reviewed base definition.
        let changed: Vec<Value> = comparisons["results"]
            .as_array()
            .context("Invalid comparison batch")?
            .iter()
            .filter(|item| item["notices"].as_array().is_some_and(|notices| !notices.is_empty()))
            .map(|item| json!({"id": item["id"], "notices": item["notices"]}))
            .collect();
        let review = json!({"format":"projections.pull-request","version":0,"repository":repository,"number":number,"url":expected,
            "base":base,"head":head,"mergeBase":merge_base,"fork":metadata["base"]["repo"]["id"]!=metadata["head"]["repo"]["id"],
            "execution":"untrusted","definition":"base","changedProjections":changed,"comparisons":comparisons});
        Ok(review)
    })();
    active.store(false, Ordering::SeqCst);
    monitor.join().map_err(|_| anyhow::anyhow!("PR cache monitor panicked"))?;
    if let Err(cleanup) = temporary.close() {
        return Err(anyhow::anyhow!(
            "PR cache cleanup failed: {cleanup}; acquisition result: {}",
            result
                .as_ref()
                .err()
                .map(|error| format!("{error:#}"))
                .unwrap_or_else(|| "completed".into())
        ));
    }
    if let Some(reason) = reason.lock().expect("PR monitor lock").as_ref() {
        return Err(result
            .err()
            .unwrap_or_else(|| anyhow::anyhow!("PR acquisition was aborted"))
            .context(reason.clone()));
    }
    result
}

/// The projections a pull request's revisions hold definition files for.
struct Definitions {
    /// The IDs of the valid definitions.
    valid: BTreeSet<String>,
    /// The IDs of the definition files that aren't valid, where a file names one.
    invalid: BTreeSet<String>,
    /// The paths of the definition files that aren't valid.
    invalid_paths: BTreeSet<String>,
}

/// The projections the `revisions` define, as the comparison reads them.
fn definitions(runner: &Runner, revisions: &[&str]) -> Result<Definitions> {
    let mut found = Definitions {
        valid: BTreeSet::new(),
        invalid: BTreeSet::new(),
        invalid_paths: BTreeSet::new(),
    };
    for revision in revisions {
        let (valid, invalid) = runner.discover_all(revision)?;
        for definition in valid {
            found.valid.insert(definition["id"].as_str().context("Missing ID")?.to_owned());
        }
        for file in invalid {
            found.invalid.extend(file["id"].as_str().map(str::to_owned));
            found.invalid_paths.extend(file["path"].as_str().map(str::to_owned));
        }
    }
    Ok(found)
}

/// Why a pull request whose merge base and head define no projections has nothing to compare.
fn nothing_to_compare(definitions: &Definitions, merge_base: &str, head: &str) -> String {
    let mut message = format!(
        "Neither the merge base ({merge_base}) nor the head ({head}) of the pull request defines any projections, so there is nothing to compare."
    );
    if !definitions.invalid_paths.is_empty() {
        let paths: Vec<&str> = definitions.invalid_paths.iter().map(String::as_str).collect();
        message.push_str(&format!(" These definition files aren't valid: {}.", paths.join(", ")));
    }
    format!("{message} {COMMITTED_ONLY}")
}

/// Says, for each projection the batch names that neither the merge base nor the head defines, where `pr` looked: the
/// shared diagnostic would name places, such as the working tree, that a pull request's isolated cache doesn't have.
/// An item the batch resolved a definition for (a built-in it found by ID, say) failed for another reason, as did one
/// whose definition file isn't valid, so their diagnostics stay as they are.
fn explain_undefined(comparisons: &mut Value, definitions: &Definitions, merge_base: &str, head: &str) {
    for item in comparisons["results"].as_array_mut().into_iter().flatten() {
        let Some(id) = item["id"].as_str().map(str::to_owned) else {
            continue;
        };
        if item["status"] != "error" || item.get("definition").is_some() || definitions.invalid.contains(&id) {
            continue;
        }
        let message = format!(
            "Projection {id} is not defined at the merge base ({merge_base}) or the head ({head}) of the pull request. {COMMITTED_ONLY}"
        );
        for diagnostic in item["diagnostics"].as_array_mut().into_iter().flatten() {
            diagnostic["message"] = json!(message);
        }
    }
}

/// The variables the GitHub CLI and Git need to reach GitHub as the person: their home, `gh`'s configuration and
/// tokens, and proxies.
const GITHUB_VARIABLES: [&str; 9] = [
    "HOME",
    "GH_CONFIG_DIR",
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
    "HTTPS_PROXY",
    "HTTP_PROXY",
    "NO_PROXY",
];

/// The runner's environment with [`GITHUB_VARIABLES`], `extra` variables passed through, and Git's installation.
pub(crate) fn github_environment(runner: &Runner, extra: &[&str]) -> Result<BTreeMap<String, String>> {
    let mut environment = runner.environment(&[])?;
    for name in GITHUB_VARIABLES.iter().chain(extra) {
        if let Ok(value) = std::env::var(name) {
            environment.insert((*name).into(), value);
        }
    }
    Runner::add_git_installation(&mut environment);
    Ok(environment)
}

/// Runs the GitHub CLI with `arguments` in `root` under `permit`: its stdout, which may be at most 1 MiB.
pub(crate) fn gh(
    runner: &Runner,
    permit: &network::Permit,
    arguments: &[&str],
    root: &Path,
    environment: &BTreeMap<String, String>,
) -> Result<String> {
    let program = network::gh_program(environment);
    let output = network::gh(runner, permit, &program, arguments, root, environment, ACQUISITION_TIMEOUT_MS)?;
    ensure!(output.len() <= 1024 * 1024, "PR acquisition stdout exceeds1MiB");
    Ok(output)
}

fn cache_size(root: &Path) -> Result<()> {
    fn visit(root: &Path, count: &mut usize, bytes: &mut u64) -> Result<()> {
        for entry in fs::read_dir(root)? {
            let entry = entry?;
            *count += 1;
            ensure!(*count <= 50_000, "PR cache exceeds50000entries");
            let metadata = match fs::symlink_metadata(entry.path()) {
                Ok(metadata) => metadata,
                Err(error) if error.kind() == std::io::ErrorKind::NotFound => continue,
                Err(error) => return Err(error.into()),
            };
            ensure!(
                !metadata.is_symlink() && (metadata.is_dir() || metadata.is_file()),
                "Unsafe PR cache entry {} ({:?})",
                entry.path().display(),
                metadata.file_type()
            );
            *bytes += metadata.len();
            ensure!(*bytes <= 256 * 1024 * 1024, "PR cache exceeds256MiB");
            if metadata.is_dir() {
                visit(&entry.path(), count, bytes)?;
            }
        }
        Ok(())
    }
    visit(root, &mut 0, &mut 0)
}
