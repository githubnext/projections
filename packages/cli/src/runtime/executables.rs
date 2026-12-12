//! The executables a definition names by path, identified for the persistent cache key.
//!
//! A built-in extractor runs a program its inputs may name by path: a prebuilt Go helper (`goHelperPath`), a
//! `terraformPath`, a command's program. Replacing that file at the same path changes what the extraction holds while
//! the definition, the tree and the environment stay as they were, so the key names each such file's identity too.
//!
//! The identity is the file's metadata, not a digest of its bytes. A helper or toolchain binary can be tens of
//! megabytes, and the key is taken for every cached extraction, hits included (a comparison takes one per revision),
//! so a digest would read the whole file every time. Replacing a file changes its metadata however it's done: writing
//! a new file and renaming it over the old one gives it another file ID (inode), and writing it in place changes its
//! modification and change times. Copies don't set the change time (`cp -p` and `rsync -t` keep only the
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
/// (`extractor.upstream`), run from a path: each file a launch starts ([`launched`]), with its identity
/// ([`identity`]), `null` when there's no file there. A relative path is from `project`, the project's directory in
/// the user's checkout, unless `tracked` (given its repository path) says the examined tree holds it as a regular file,
/// whose bytes the key's tree already identifies. A name looked up on `PATH` (`go`, `terraform`) isn't a path: the
/// environment's toolchain commands identify those.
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

/// The file a launch of `program` starts, when a path names it and the examined tree doesn't hold it.
fn located(project: &Path, program: &Program, tracked: impl Fn(&str) -> bool) -> Option<String> {
    let named = &program.program;
    if !named.contains(['/', '\\']) {
        return None;
    }
    if Path::new(named).is_absolute() {
        return Some(launched(named, |path| Path::new(path).is_file()));
    }
    let relative = match &program.directory {
        Some(directory) => format!("{directory}/{named}"),
        None => named.clone(),
    };
    let relative = launched(&relative, |relative| project.join(relative).is_file());
    // A path that leaves the repository has no repository path, and so no tree holds it.
    if projections_extractor_sdk::project_path(crate::project::prefix(), &relative).is_ok_and(|path| tracked(&path)) {
        return None;
    }
    Some(project.join(relative).to_string_lossy().into_owned())
}

/// The file a process launch of `path` starts: on Windows, one not ending in `.exe` with `.exe` added when `exists`
/// says that file is there, as a launch tries it first. Elsewhere `path` itself.
fn launched(path: &str, exists: impl Fn(&str) -> bool) -> String {
    let suffix = std::env::consts::EXE_SUFFIX;
    let suffixed = format!("{path}{suffix}");
    let bare = !suffix.is_empty() && !path.to_ascii_lowercase().ends_with(suffix);
    if bare && exists(&suffixed) { suffixed } else { path.to_owned() }
}

/// The identity of the file at `path`, following links: its size, modification time and, where the platform has them,
/// its file ID and change time: the device, inode and status-change time on Unix, the volume, file ID and change time
/// on Windows. `null` when nothing is there.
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
    windows::add(path, &mut identity);
    identity
}

/// `time` as `[seconds, nanoseconds]` since the Unix epoch, `null` when unknown.
fn time(time: Option<SystemTime>) -> Value {
    time.and_then(|time| time.duration_since(UNIX_EPOCH).ok())
        .map_or(Value::Null, |since| json!([since.as_secs(), since.subsec_nanos()]))
}

/// What Windows identifies a file by beyond the standard library's metadata, whose creation time a write in place
/// leaves as it was.
#[cfg(windows)]
mod windows {
    use std::{fs::File, os::windows::io::AsRawHandle, path::Path};

    use serde_json::{Value, json};
    use windows_sys::Win32::Storage::FileSystem::{
        FILE_BASIC_INFO, FILE_ID_INFO, FILE_INFO_BY_HANDLE_CLASS, FileBasicInfo, FileIdInfo, GetFileInformationByHandleEx,
    };

    /// Adds the file's change time (`changed`, which a write or a change of its attributes moves on) and, where its
    /// file system has them, its volume and file ID (`volume`, `file`), each when it can be read.
    pub(super) fn add(path: &Path, identity: &mut Value) {
        let Ok(file) = File::open(path) else {
            return;
        };
        if let Some(basic) = information::<FILE_BASIC_INFO>(&file, FileBasicInfo) {
            identity["changed"] = json!(basic.ChangeTime);
        }
        if let Some(id) = information::<FILE_ID_INFO>(&file, FileIdInfo) {
            identity["volume"] = json!(id.VolumeSerialNumber);
            identity["file"] = json!(id.FileId.Identifier);
        }
    }

    /// The `class` of information Windows holds about `file`, when it can be read.
    fn information<T>(file: &File, class: FILE_INFO_BY_HANDLE_CLASS) -> Option<T> {
        let mut information = std::mem::MaybeUninit::<T>::zeroed();
        let size = u32::try_from(size_of::<T>()).ok()?;
        // SAFETY: the handle is open for the call, and the buffer is `size` bytes of a `T`, the type `class` fills.
        let read = unsafe { GetFileInformationByHandleEx(file.as_raw_handle(), class, information.as_mut_ptr().cast(), size) };
        // SAFETY: a successful call filled it; a zeroed `T`, a plain C structure, is valid besides.
        (read != 0).then(|| unsafe { information.assume_init() })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Longer than a tick of the coarsest clock a file system stamps times from (Linux's at its lowest rate, 10 ms, and
    /// Windows' default, 15.6 ms).
    #[cfg(any(unix, windows))]
    const CLOCK_TICK: std::time::Duration = std::time::Duration::from_millis(50);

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
    fn a_path_is_identified_as_the_file_a_launch_starts() {
        let directory = tempfile::tempdir().unwrap();
        let named = directory.path().join("helper").to_string_lossy().into_owned();
        let started = format!("{named}{}", std::env::consts::EXE_SUFFIX);
        fs::write(&started, "helper").unwrap();
        let found = identities(directory.path(), &go(&named), |_| false);
        assert_eq!(found.keys().collect::<Vec<_>>(), [&started]);
        assert_eq!(found[&started]["size"], "helper".len());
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

        // Rewritten in place, the same size, with its old modification time restored, as `cp -p` would. File systems
        // stamp times from a clock that advances a tick at a time, so the rewrite waits for the next one.
        #[cfg(any(unix, windows))]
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
