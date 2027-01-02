//! The working tree, watched for the Inspector: which projection parts changed,
//! so a live preview re-extracts, reloads a renderer or recomputes a comparison
//! as their files are saved.
//!
//! Every poll fingerprints (size, modification time and content) the definition files,
//! each definition's declared extractor, renderer and comparator files and its
//! structural rules file, a custom renderer's development server record, the
//! files `git status` reports as changed or untracked, which is what an
//! extractor examining the working tree sees beyond `HEAD`, and the files each
//! definition's `execution.buildOutputs` matches, which it reads though Git
//! usually ignores them.
//!
//! Editors don't save atomically: many truncate and then write, some in chunks.
//! A change is reported, and a run reads the files, only once they have been
//! quiet for [`QUIET`], so neither sees a half-written file.
//!
//! Where the default branch is comes from Git, but only once the refs could
//! have moved it ([`DefaultBranch`]), so an idle poll runs one Git process.

use crate::{dev_server, fixtures, runtime::Runner};
use serde_json::Value;
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Mutex, OnceLock, PoisonError},
    time::{Duration, Instant, SystemTime},
};

/// Directories are walked to at most this many entries per declared source.
const WALK_LIMIT: usize = 5000;
const SKIPPED: [&str; 4] = ["node_modules", ".git", "target", "__pycache__"];

/// How long files must be unchanged before a change is reported or a run reads them.
pub const QUIET: Duration = Duration::from_millis(120);
/// The longest a change or a run waits for files to settle: a file written
/// continuously is read as it is.
pub const SETTLE_LIMIT: Duration = Duration::from_secs(2);
const SETTLE_STEP: Duration = Duration::from_millis(30);
/// A ref store entry modified this recently may change again within the same
/// modification time, so the default branch isn't taken from the cache then
/// (as Git treats racily clean index entries).
const RACY: Duration = Duration::from_secs(2);

/// A change to report: `definitions`, `working-tree` (what extractors examine),
/// or `extractor:<id>`, `renderer:<id>`, `comparator:<id>`, `rules:<id>` (its
/// `<id>.rules.yaml` beside the definition, which judges the extractions the
/// working tree's definition makes) and `scenarios:<id>` (a custom renderer
/// package's `scenarios.json`).
pub type Change = String;

/// One fingerprint per change kind.
pub type State = BTreeMap<Change, fixtures::Fingerprint>;

fn walk(path: &Path, paths: &mut Vec<PathBuf>) {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        paths.push(path.to_path_buf());
        return;
    };
    paths.push(path.to_path_buf());
    if !metadata.is_dir() || paths.len() >= WALK_LIMIT {
        return;
    }
    let Ok(entries) = fs::read_dir(path) else {
        return;
    };
    let mut entries: Vec<_> = entries.filter_map(Result::ok).collect();
    entries.sort_by_key(fs::DirEntry::file_name);
    for entry in entries {
        if SKIPPED.iter().any(|skipped| entry.file_name() == *skipped) {
            continue;
        }
        walk(&entry.path(), paths);
        if paths.len() >= WALK_LIMIT {
            return;
        }
    }
}

/// The paths a definition declares for a part (relative to its project), in
/// the checkout at `root`: its `sources`, and for an extractor command, the
/// arguments that name files in the checkout.
fn declared(root: &Path, part: &Value) -> Vec<PathBuf> {
    let mut paths = Vec::new();
    let resolved = |relative: &str| crate::project::resolve(relative).ok().filter(|path| !path.is_empty());
    let mut add = |relative: &str| {
        if let Some(path) = resolved(relative) {
            walk(&root.join(path), &mut paths);
        }
    };
    for source in part["sources"].as_array().into_iter().flatten() {
        add(source.as_str().unwrap_or_default());
    }
    for argument in part["command"].as_array().into_iter().flatten() {
        let argument = argument.as_str().unwrap_or_default();
        if resolved(argument).is_some_and(|path| root.join(path).is_file()) {
            add(argument);
        }
    }
    // A custom comparator's file: the comparator itself (a string), or its `file`.
    let file = part
        .as_str()
        .filter(|path| projections_comparator_runtime::is_comparator_file(path));
    if let Some(file) = file.or_else(|| part["file"].as_str()) {
        add(file);
    }
    for directory in ["bundle", "source"].into_iter().filter_map(|key| part[key].as_str()) {
        add(directory);
    }
    paths
}

/// The definitions in the working tree, read leniently: a definition being
/// edited may be invalid, and still changes `definitions`. The paths include
/// each folder definition's catalogs
/// ([`crate::layout::catalog_files_on_disk`]), and each file in the flat
/// layout, which is never read as a definition but is reported as invalid.
fn definitions(root: &Path) -> (Vec<PathBuf>, Vec<Value>) {
    let mut paths = Vec::new();
    let mut definitions = Vec::new();
    for directory in crate::project::directories() {
        paths.push(root.join(&directory));
        for (file, layout) in crate::layout::definition_files_on_disk(root, &directory) {
            if layout != crate::layout::Layout::Folder {
                paths.push(file);
                continue;
            }
            if let Some(folder) = file.parent() {
                paths.extend(crate::layout::catalog_files_on_disk(&folder.join(crate::layout::MESSAGES)));
            }
            if let Some(definition) = fs::read(&file)
                .ok()
                .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
                .filter(|definition| definition["id"].is_string())
            {
                definitions.push(definition);
            }
            paths.push(file);
        }
    }
    (paths, definitions)
}

/// Whether the working tree holds a definition file, in a layout this CLI reads or a later one, valid or not; without
/// one, runners use the built-in defaults. What a file holds doesn't matter: a later format's, or a broken one, is
/// reported as it is rather than passed over for the defaults.
pub fn authored(root: &Path) -> bool {
    crate::project::directories().iter().any(|directory| {
        !crate::layout::definition_files_on_disk(root, directory).is_empty() || crate::newer::present_on_disk(root, directory)
    })
}

/// Fingerprints the working tree of the checkout at `root`.
pub fn state(runner: &Runner, root: &Path, default_branch: &DefaultBranch) -> State {
    let mut state = State::new();
    let (paths, definitions) = definitions(root);
    state.insert("definitions".into(), fixtures::fingerprint(&paths));
    for definition in &definitions {
        let id = definition["id"].as_str().unwrap_or_default();
        state.insert(
            format!("extractor:{id}"),
            fixtures::fingerprint(&declared(root, &definition["extractor"])),
        );
        let mut renderer = declared(root, &definition["renderer"]);
        if let Some(package) = dev_server::package(root, definition) {
            renderer.push(package.join(dev_server::RECORD));
            state.insert(format!("scenarios:{id}"), fixtures::fingerprint(&[package.join("scenarios.json")]));
        }
        state.insert(format!("renderer:{id}"), fixtures::fingerprint(&renderer));
        state.insert(
            format!("comparator:{id}"),
            fixtures::fingerprint(&declared(root, &definition["comparator"])),
        );
        let rules: Vec<PathBuf> = crate::runtime::rules_paths(id).iter().map(|path| root.join(path)).collect();
        state.insert(format!("rules:{id}"), fixtures::fingerprint(&rules));
    }
    // What extractors examine: the status itself, and every file it lists, so
    // editing an already modified file is a change too.
    #[expect(
        clippy::disallowed_methods,
        reason = "the fingerprint still covers HEAD and the index: a status that fails only misses unstaged edits until it reads again"
    )]
    let status = runner
        .git(
            root,
            &["status", "--porcelain=v1", "-z", "--untracked-files=all"],
            None,
            16 * 1024 * 1024,
        )
        .unwrap_or_default();
    let mut changed = vec![root.join(".git").join("HEAD"), root.join(".git").join("index")];
    for entry in status.split(|byte| *byte == 0) {
        if let Some(path) = entry.get(3..).and_then(|path| std::str::from_utf8(path).ok()) {
            changed.push(root.join(path));
        }
    }
    // And the build outputs each definition declares, which Git usually ignores.
    let outputs: std::collections::BTreeSet<String> = definitions
        .iter()
        .flat_map(|definition| crate::runtime::build_output_files(root, definition))
        .collect();
    changed.extend(outputs.iter().map(|path| root.join(path)));
    let mut fingerprint = fixtures::fingerprint(&changed);
    fingerprint.push(Some((
        outputs
            .iter()
            .flat_map(|path| path.bytes().chain([0]))
            .fold(0u64, |hash, byte| hash.wrapping_mul(31).wrapping_add(u64::from(byte))),
        None,
        0,
    )));
    fingerprint.push(Some((status.len() as u64, None, 0)));
    fingerprint.push(Some((
        status
            .iter()
            .fold(0u64, |hash, byte| hash.wrapping_mul(31).wrapping_add(u64::from(*byte))),
        None,
        0,
    )));
    state.insert("working-tree".into(), fingerprint);
    // Where the default branch is: Branch changes is named and counted from it, and it moves (a fetch, a commit in
    // another worktree) with nothing here changing. Its own kind, since a working-tree result isn't out of date then.
    state.insert("default-branch".into(), vec![Some((default_branch.tip(runner, root), None, 0))]);
    state
}

/// Where the default branch is, read with Git again only once the refs could have moved it. Git updates a ref by
/// writing a lock file and renaming it into place, so any ref update, a new ref that a name could now resolve to
/// included, changes the modification time of a directory under `refs`, of `packed-refs` or of the reftable stack.
#[derive(Default)]
pub struct DefaultBranch {
    /// The repository's Git common directory, which holds its refs; `None` when Git can't name it.
    common: OnceLock<Option<PathBuf>>,
    /// The ref store's signature when the tip was read, and the tip's hash.
    cached: Mutex<Option<(Signature, u64)>>,
}

/// Each ref store directory and file, with its modification time and size, or `None` when it doesn't exist.
type Signature = BTreeMap<PathBuf, Option<(SystemTime, u64)>>;

impl DefaultBranch {
    /// A hash of the default branch's commit, as [`crate::history::default_branch`] names it.
    fn tip(&self, runner: &Runner, root: &Path) -> u64 {
        let common = self.common.get_or_init(|| runner.common_directory().ok());
        // Read before Git is, so a ref that moves in between is read again next time.
        let signature = common.as_deref().and_then(signature);
        let mut cached = self.cached.lock().unwrap_or_else(PoisonError::into_inner);
        if let (Some(signature), Some((known, tip))) = (&signature, cached.as_ref())
            && signature == known
        {
            return *tip;
        }
        let tip = crate::history::default_branch(runner, root)
            .and_then(|branch| runner.resolve(root, &branch).ok())
            .unwrap_or_default()
            .bytes()
            .fold(0u64, |hash, byte| hash.wrapping_mul(31).wrapping_add(u64::from(byte)));
        *cached = signature.map(|signature| (signature, tip));
        tip
    }
}

/// The ref store of the Git common directory `common`: `packed-refs`, and every directory under `refs` and
/// `reftable`. `None` when an entry was modified within [`RACY`] (or its time can't be read), so it can't be trusted.
fn signature(common: &Path) -> Option<Signature> {
    let now = SystemTime::now();
    let mut signature = Signature::new();
    let mut pending = vec![common.join("refs"), common.join("reftable")];
    let mut add = |path: PathBuf| -> Option<bool> {
        let Ok(metadata) = fs::metadata(&path) else {
            signature.insert(path, None);
            return Some(false);
        };
        let modified = metadata.modified().ok()?;
        if now.duration_since(modified).map_or(true, |age| age < RACY) {
            return None;
        }
        signature.insert(path, Some((modified, metadata.len())));
        Some(metadata.is_dir())
    };
    add(common.join("packed-refs"))?;
    while let Some(directory) = pending.pop() {
        if !add(directory.clone())? {
            continue;
        }
        for entry in fs::read_dir(&directory).ok()?.flatten() {
            if entry.file_type().is_ok_and(|kind| kind.is_dir()) {
                pending.push(entry.path());
            }
        }
    }
    Some(signature)
}

/// Samples until the sample is unchanged for [`QUIET`], or [`SETTLE_LIMIT`]
/// has passed, and returns the last sample.
pub fn settle<T: PartialEq>(mut sample: impl FnMut() -> T, first: T) -> T {
    let start = Instant::now();
    let mut current = first;
    let mut quiet_since = Instant::now();
    while quiet_since.elapsed() < QUIET && start.elapsed() < SETTLE_LIMIT {
        std::thread::sleep(SETTLE_STEP);
        let next = sample();
        if next != current {
            current = next;
            quiet_since = Instant::now();
        }
    }
    current
}

/// The files a working-tree run of projection `id` reads as its program: the
/// definition files (any of them may be the one being written), and the
/// projection's declared extractor and comparator sources.
pub fn inputs(root: &Path, id: &str) -> Vec<PathBuf> {
    let (mut paths, definitions) = definitions(root);
    if let Some(definition) = definitions.iter().find(|definition| definition["id"] == id) {
        for part in ["extractor", "comparator"] {
            paths.extend(declared(root, &definition[part]));
        }
    }
    paths
}

/// Fingerprints a working-tree run's inputs once they have settled: at once
/// when none was modified within [`QUIET`], else after they have been quiet.
pub fn settled_inputs(root: &Path, id: &str) -> fixtures::Fingerprint {
    let sample = || fixtures::fingerprint(&inputs(root, id));
    let first = sample();
    let now = SystemTime::now();
    let recent = first
        .iter()
        .flatten()
        .any(|(_, modified, _)| modified.is_some_and(|modified| now.duration_since(modified).map_or(true, |age| age < QUIET)));
    if recent { settle(sample, first) } else { first }
}

/// The change kinds whose fingerprints differ between two states.
pub fn changes(before: &State, after: &State) -> Vec<Change> {
    let mut kinds: Vec<Change> = after
        .iter()
        .filter(|(kind, fingerprint)| before.get(*kind) != Some(fingerprint))
        .map(|(kind, _)| kind.clone())
        .collect();
    kinds.extend(before.keys().filter(|kind| !after.contains_key(*kind)).cloned());
    kinds
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn settling_waits_until_the_sample_is_quiet() {
        let started = Instant::now();
        let mut samples = [1, 2, 2, 3].into_iter();
        let mut at = Vec::new();
        let settled = settle(
            || {
                at.push(Instant::now());
                samples.next().unwrap_or(3)
            },
            0,
        );
        // The repeated 2 is a pause of one step, shorter than QUIET, so settling goes on to 3. A loaded runner can
        // oversleep that step past QUIET; then the pause really was quiet, and settling rightly stops at 2.
        let pause = at[2].duration_since(at[1]);
        let margin = Duration::from_millis(10);
        if pause + margin < QUIET {
            assert_eq!(settled, 3);
            assert!(started.elapsed() >= QUIET + SETTLE_STEP * 3);
        } else if pause > QUIET + margin {
            assert_eq!(settled, 2);
        } else {
            assert!(settled == 2 || settled == 3);
        }
        assert!(started.elapsed() < SETTLE_LIMIT);
        let started = Instant::now();
        let mut count = 0;
        assert_eq!(
            settle(
                || {
                    count += 1;
                    count
                },
                0
            ),
            count
        );
        assert!(started.elapsed() >= SETTLE_LIMIT);
    }

    #[test]
    fn a_folder_definitions_catalogs_are_among_its_inputs() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let folder = root.join(".github/projections/map");
        fs::create_dir_all(folder.join("messages/notes")).unwrap();
        fs::write(folder.join("projection.json"), r#"{"id": "map"}"#).unwrap();
        fs::write(folder.join("messages/es.json"), "{}").unwrap();
        fs::write(folder.join("messages/notes/readme.md"), "").unwrap();
        let inputs = inputs(root, "map");
        assert!(inputs.contains(&folder.join("messages")), "{inputs:?}");
        assert!(inputs.contains(&folder.join("messages/es.json")), "{inputs:?}");
        assert!(
            !inputs.iter().any(|path| path.starts_with(folder.join("messages/notes"))),
            "{inputs:?}"
        );
    }

    #[cfg(unix)]
    #[test]
    fn linked_catalogs_are_never_followed() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let outside = root.join("outside");
        fs::create_dir_all(&outside).unwrap();
        fs::write(outside.join("fr.json"), "{}").unwrap();
        let folder = root.join(".github/projections/map");
        fs::create_dir_all(folder.join("messages")).unwrap();
        fs::write(folder.join("projection.json"), r#"{"id": "map"}"#).unwrap();
        std::os::unix::fs::symlink(outside.join("fr.json"), folder.join("messages/fr.json")).unwrap();
        assert!(!inputs(root, "map").contains(&folder.join("messages/fr.json")));
        fs::remove_file(folder.join("messages/fr.json")).unwrap();
        fs::remove_dir(folder.join("messages")).unwrap();
        std::os::unix::fs::symlink(&outside, folder.join("messages")).unwrap();
        assert!(!inputs(root, "map").iter().any(|path| path.starts_with(folder.join("messages"))));
    }

    #[test]
    fn changes_name_added_removed_and_altered_kinds() {
        let mut before = State::new();
        before.insert("definitions".into(), vec![Some((1, None, 0))]);
        before.insert("extractor:a".into(), vec![Some((1, None, 0))]);
        let mut after = before.clone();
        after.insert("definitions".into(), vec![Some((2, None, 0))]);
        after.remove("extractor:a");
        after.insert("renderer:b".into(), vec![None]);
        assert_eq!(changes(&before, &after), ["definitions", "renderer:b", "extractor:a"]);
        assert!(changes(&after, &after).is_empty());
    }

    #[test]
    fn the_default_branch_moving_is_its_own_change() {
        let directory = tempfile::tempdir().unwrap();
        let root = directory.path();
        let git = |args: &[&str]| {
            let output = std::process::Command::new("git")
                .args(["-c", "user.name=T", "-c", "user.email=t@example.invalid"])
                .args(args)
                .current_dir(root)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
            String::from_utf8(output.stdout).unwrap().trim().to_owned()
        };
        git(&["init", "--quiet", "--initial-branch=main"]);
        fs::write(root.join("a.txt"), "a\n").unwrap();
        git(&["add", "."]);
        git(&["commit", "--quiet", "-m", "Start"]);
        git(&["checkout", "--quiet", "-b", "feature"]);
        let runner = Runner::new(root.to_path_buf(), false);
        let default_branch = DefaultBranch::default();
        // Refs modified just now, or dated after now, may still change unseen, so they aren't cached.
        stamp(&root.join(".git/refs"), SystemTime::now() + Duration::from_secs(3600));
        let before = state(&runner, root, &default_branch);
        assert!(default_branch.cached.lock().unwrap().is_none());
        // main moves on, as a commit in another worktree moves it: nothing in this one changes.
        let advance = || {
            let advanced = git(&["commit-tree", "-m", "Advance", "-p", "main", "main^{tree}"]);
            git(&["update-ref", "refs/heads/main", &advanced]);
        };
        advance();
        assert_eq!(changes(&before, &state(&runner, root, &default_branch)), ["default-branch"]);
        // Once the refs are older, the default branch comes from the cache, until a ref moves: the move is read at once
        // while it is recent, and from the changed signature after.
        stamp(&root.join(".git/refs"), hours_ago(1));
        let before = state(&runner, root, &default_branch);
        assert!(default_branch.cached.lock().unwrap().is_some());
        assert!(changes(&before, &state(&runner, root, &default_branch)).is_empty());
        advance();
        stamp(&root.join(".git/refs"), hours_ago(2));
        assert_eq!(changes(&before, &state(&runner, root, &default_branch)), ["default-branch"]);
        // A fetch that rewrites packed refs moves it too.
        git(&["pack-refs", "--all", "--prune"]);
        stamp(&root.join(".git/refs"), hours_ago(3));
        stamp(&root.join(".git/packed-refs"), hours_ago(3));
        let before = state(&runner, root, &default_branch);
        assert!(default_branch.cached.lock().unwrap().is_some());
        let main = git(&["rev-parse", "main"]);
        let advanced = git(&["commit-tree", "-m", "Advance", "-p", "main", "main^{tree}"]);
        let packed = fs::read_to_string(root.join(".git/packed-refs")).unwrap();
        fs::write(root.join(".git/packed-refs.lock"), packed.replace(&main, &advanced)).unwrap();
        fs::rename(root.join(".git/packed-refs.lock"), root.join(".git/packed-refs")).unwrap();
        stamp(&root.join(".git/packed-refs"), hours_ago(4));
        assert_eq!(changes(&before, &state(&runner, root, &default_branch)), ["default-branch"]);
    }

    /// `path`, a file or a directory, opened to set its times.
    fn open_attributes(path: &Path) -> fs::File {
        #[cfg(windows)]
        {
            use std::os::windows::fs::OpenOptionsExt;
            // FILE_WRITE_ATTRIBUTES, and FILE_FLAG_BACKUP_SEMANTICS, without which Windows opens no directory.
            fs::OpenOptions::new()
                .access_mode(0x100)
                .custom_flags(0x0200_0000)
                .open(path)
                .unwrap()
        }
        #[cfg(not(windows))]
        fs::File::open(path).unwrap()
    }

    fn hours_ago(hours: u64) -> SystemTime {
        SystemTime::now() - Duration::from_secs(hours * 3600)
    }

    /// Sets the modification time of `path`, and of every directory under it, to `time`.
    fn stamp(path: &Path, time: SystemTime) {
        open_attributes(path).set_modified(time).unwrap();
        if path.is_dir() {
            for entry in fs::read_dir(path).unwrap().flatten() {
                if entry.file_type().unwrap().is_dir() {
                    stamp(&entry.path(), time);
                }
            }
        }
    }
}
