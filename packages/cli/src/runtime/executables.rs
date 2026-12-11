//! The executables a definition names by path, identified for the persistent cache key.
//!
//! A built-in extractor runs a program its inputs may name by path: a prebuilt Go helper (`goHelperPath`), a
//! `terraformPath`, a command's program. Replacing that file at the same path changes what the extraction holds while
//! the definition, the tree and the environment stay as they were, so the key names each such file's identity too.
//!
//! The identity is the file's metadata, not a digest of its bytes. A helper or toolchain binary can be tens of
//! megabytes, and the key is taken for every cached extraction, hits included (a comparison takes one per revision),
//! so a digest would read the whole file every time. Replacing a file changes its metadata however it's done: writing
//! a new file and renaming it over the old one gives it another inode, and writing it in place changes its
//! modification and status-change times. No copy can set the status-change time (`cp -p` and `rsync -t` keep only the
//! modification time), so a same-sized file copied in place with its old modification time is told apart as well. A
//! change of mode or owner alone also changes it, which costs one needless extraction, never a stale one.

use std::{
    collections::BTreeMap,
    fs,
    path::Path,
    time::{SystemTime, UNIX_EPOCH},
};

use serde_json::{Value, json};

use crate::extractors::{Program, programs};

/// The executables `definition`'s built-in extractor, and each built-in its custom one builds on
/// (`extractor.upstream`), run from a path: each path as it resolves, with its file's identity ([`identity`]), `null`
/// when there's no file there. A relative path is from `project`, the project's directory in the user's checkout,
/// unless `tracked` (given its repository path) says the examined tree holds it, which the key's tree already
/// identifies. A name looked up on `PATH` (`go`, `terraform`) isn't a path: the environment's toolchain commands
/// identify those.
pub(super) fn identities(project: &Path, definition: &Value, tracked: impl Fn(&str) -> bool) -> BTreeMap<String, Value> {
    let upstream = definition["extractor"]["upstream"]
        .as_object()
        .into_iter()
        .flatten()
        .map(|(_, entry)| json!({"extractor": entry["extractor"], "inputs": entry["inputs"]}));
    std::iter::once(definition.clone())
        .chain(upstream)
        .flat_map(|definition| programs(&definition))
        .filter_map(|program| located(project, &program, &tracked))
        .map(|path| {
            let identity = identity(Path::new(&path));
            (path, identity)
        })
        .collect()
}

/// Where `program` runs from, when a path names it and the examined tree doesn't hold it.
fn located(project: &Path, program: &Program, tracked: impl Fn(&str) -> bool) -> Option<String> {
    let named = &program.program;
    if !named.contains(['/', '\\']) {
        return None;
    }
    if Path::new(named).is_absolute() {
        return Some(named.clone());
    }
    let relative = match &program.directory {
        Some(directory) => format!("{directory}/{named}"),
        None => named.clone(),
    };
    // A path that leaves the repository has no repository path, and so no tree holds it.
    if projections_extractor_sdk::project_path(crate::project::prefix(), &relative).is_ok_and(|path| tracked(&path)) {
        return None;
    }
    Some(project.join(relative).to_string_lossy().into_owned())
}

/// The identity of the file at `path`, following links: its size, modification time and, where the platform has them,
/// its device, inode and status-change time (Unix) or creation time (Windows). `null` when nothing is there.
fn identity(path: &Path) -> Value {
    let Ok(metadata) = fs::metadata(path) else {
        return Value::Null;
    };
    #[cfg_attr(not(any(unix, windows)), expect(unused_mut, reason = "only Unix and Windows add more"))]
    let mut identity = json!({"size": metadata.len(), "modified": time(metadata.modified().ok())});
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        identity["device"] = json!(metadata.dev());
        identity["inode"] = json!(metadata.ino());
        identity["changed"] = json!([metadata.ctime(), metadata.ctime_nsec()]);
    }
    #[cfg(windows)]
    {
        identity["created"] = time(metadata.created().ok());
    }
    identity
}

/// `time` as `[seconds, nanoseconds]` since the Unix epoch, `null` when unknown.
fn time(time: Option<SystemTime>) -> Value {
    time.and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(Value::Null, |since| json!([since.as_secs(), since.subsec_nanos()]))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Longer than a tick of the coarsest clock a file system stamps times from (Linux's, at its lowest rate).
    #[cfg(unix)]
    const CLOCK_TICK: std::time::Duration = std::time::Duration::from_millis(20);

    fn go(helper: &str) -> Value {
        json!({"extractor": "go-public-api", "inputs": {"goHelperPath": helper}})
    }

    #[test]
    fn a_helper_named_by_path_is_identified_until_the_tree_holds_it() {
        let project = tempfile::tempdir().unwrap();
        let outside = tempfile::tempdir().unwrap();
        let helper = outside.path().join("helper");
        fs::write(&helper, "first").unwrap();
        let absolute = helper.to_string_lossy().into_owned();
        let untracked = |_: &str| false;

        let found = identities(project.path(), &go(&absolute), untracked);
        assert_eq!(found.keys().collect::<Vec<_>>(), [&absolute]);
        assert_eq!(found[&absolute]["size"], "first".len());

        // A relative one is from the project, and the tree's identity covers it when the tree holds it.
        let relative = identities(project.path(), &go("./bin/helper"), untracked);
        let resolved = project.path().join("./bin/helper").to_string_lossy().into_owned();
        assert_eq!(relative[&resolved], Value::Null);
        assert!(identities(project.path(), &go("./bin/helper"), |path| path == "bin/helper").is_empty());

        // Names looked up on PATH aren't identified, nor is anything an extractor that runs nothing names.
        assert!(
            identities(
                project.path(),
                &json!({"extractor": "go-public-api", "inputs": {"goPath": "go"}}),
                untracked
            )
            .is_empty()
        );
        assert!(identities(project.path(), &json!({"extractor": "repository-map"}), untracked).is_empty());

        // A built-in a custom extractor builds on counts too.
        let custom = json!({"extractor": {"command": ["x"], "upstream": {"api": go(&absolute)}}});
        assert!(identities(project.path(), &custom, untracked).contains_key(&absolute));
    }

    #[test]
    fn replacing_a_file_at_the_same_path_changes_its_identity() {
        let directory = tempfile::tempdir().unwrap();
        let path = directory.path().join("helper");
        fs::write(&path, "first").unwrap();
        let first = identity(&path);
        assert_eq!(first, identity(&path));

        // Built anew and renamed over it, as a build writing its output does.
        let built = directory.path().join("helper.new");
        fs::write(&built, "other").unwrap();
        fs::rename(&built, &path).unwrap();
        let renamed = identity(&path);
        assert_ne!(renamed, first);

        // Rewritten in place, the same size, with its old modification time restored, as `cp -p` would. Linux stamps
        // times from a clock that advances a tick at a time, so the rewrite waits for the next one.
        #[cfg(unix)]
        {
            let modified = fs::metadata(&path).unwrap().modified().unwrap();
            std::thread::sleep(CLOCK_TICK);
            fs::write(&path, "third").unwrap();
            fs::File::options().write(true).open(&path).unwrap().set_modified(modified).unwrap();
            let rewritten = identity(&path);
            assert_eq!(rewritten["modified"], renamed["modified"]);
            assert_ne!(rewritten, renamed);
        }

        fs::remove_file(&path).unwrap();
        assert_eq!(identity(&path), Value::Null);
    }
}
