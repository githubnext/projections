//! The programs' build directories in the per-user cache, `swift-builds/<helpers>-<toolchain>`, and how
//! `projections cache prune` trims them. A build directory is named for the helper set the CLI unpacked (its version
//! and the digest of its files, `<version>-<digest>`) and the Swift toolchain that built it, so a newer CLI builds
//! into a new one and the old one stays until pruned. A run holds a shared lock on `swift-builds/.lock` while it
//! builds and runs a program; a prune holds the exclusive one while it removes directories.

use anyhow::{Context as _, Result, bail};
use std::fs::{self, File, OpenOptions};
use std::path::{Path, PathBuf};

/// The directory, beside the helper directories in the per-user cache, that holds the programs' build directories.
pub const BUILDS: &str = "swift-builds";

/// The lock file in [`BUILDS`]: shared while a run builds or runs a program, exclusive while a prune removes builds.
const LOCK: &str = ".lock";

/// How many hexadecimal digits of the helper set's digest end its identity (`crate::cache::identity` in the CLI).
const HELPER_DIGITS: usize = 32;

/// How many hexadecimal digits of the toolchain's hash end a build directory's name.
pub(crate) const TOOLCHAIN_DIGITS: usize = 16;

/// The lock on [`BUILDS`] a run holds while it builds and runs a program, released when dropped.
pub(crate) struct InUse(File);

impl Drop for InUse {
    fn drop(&mut self) {
        // A lock that can't be released closes with the file.
        let _ = self.0.unlock();
    }
}

/// Waits for the shared lock on the build directories in `builds`, which a prune can't take while it's held.
pub(crate) fn in_use(builds: &Path) -> Result<InUse> {
    let file = lock_file(builds)?;
    file.lock_shared()
        .with_context(|| format!("Cannot lock {}", builds.join(LOCK).display()))?;
    Ok(InUse(file))
}

fn lock_file(builds: &Path) -> Result<File> {
    private_directory(builds)?;
    OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(builds.join(LOCK))
        .with_context(|| format!("Cannot open {}", builds.join(LOCK).display()))
}

/// Creates `path` if missing, only its owner able to enter it (mode 700 on Unix, whatever the umask), and requires a
/// real directory that only its owner, the current user, can write: a program built in it runs without `--trust`, so no
/// one else may replace it. On Windows, the per-user cache is private by its ACLs.
pub(crate) fn private_directory(path: &Path) -> Result<()> {
    if fs::symlink_metadata(path).is_err() {
        #[cfg_attr(not(unix), allow(unused_mut))]
        let mut builder = fs::DirBuilder::new();
        builder.recursive(true);
        #[cfg(unix)]
        {
            use std::os::unix::fs::DirBuilderExt;
            builder.mode(0o700);
        }
        builder.create(path).with_context(|| format!("Cannot create {}", path.display()))?;
    }
    let metadata = fs::symlink_metadata(path)?;
    if !metadata.is_dir() || metadata.is_symlink() {
        bail!("The Swift build directory {} must be a directory, not a link", path.display());
    }
    owner_only(path, &metadata)
}

#[cfg(unix)]
fn owner_only(path: &Path, metadata: &fs::Metadata) -> Result<()> {
    use std::os::unix::fs::MetadataExt;
    if metadata.uid() != unsafe { libc::geteuid() } {
        bail!("The Swift build directory {} must be owned by the current user", path.display());
    }
    if metadata.mode() & 0o022 != 0 {
        bail!(
            "The Swift build directory {} must be writable only by its owner; make it private with `chmod go-w {}`",
            path.display(),
            path.display()
        );
    }
    Ok(())
}

#[cfg(not(unix))]
fn owner_only(_: &Path, _: &fs::Metadata) -> Result<()> {
    Ok(())
}

/// What [`prune`] did to the build directories.
#[derive(Debug, Default, PartialEq, Eq)]
pub struct Pruned {
    /// The directory holding them.
    pub path: PathBuf,
    /// Their size in bytes before and after.
    pub before: u64,
    pub after: u64,
    /// The build directories removed.
    pub removed: usize,
    /// Whether a run was building or running a program, so they were left alone.
    pub busy: bool,
}

/// Removes the build directories under the per-user cache `base` that an older CLI built, or another build of this
/// CLI's version: those whose helper set isn't `current` (this CLI's, `<version>-<digest>`) and whose version is older
/// than its or the same. A newer CLI's builds stay, so two installed versions don't remove each other's. Every
/// toolchain's build of this CLI's helpers stays: telling a toolchain the machine no longer has from one on another
/// `PATH` would take running every Swift. A name that isn't a build directory's is left alone.
pub fn prune(base: &Path, current: &str) -> Result<Pruned> {
    let path = base.join(BUILDS);
    let mut pruned = Pruned {
        path: path.clone(),
        ..Pruned::default()
    };
    if !path.is_dir() {
        return Ok(pruned);
    }
    let file = lock_file(&path)?;
    let measured = || -> Result<Vec<(PathBuf, String, u64)>> {
        let mut builds = Vec::new();
        for entry in fs::read_dir(&path).with_context(|| format!("Cannot read {}", path.display()))? {
            let entry = entry?;
            let name = entry.file_name().to_string_lossy().into_owned();
            if entry.file_type()?.is_dir() && helpers(&name).is_some() {
                builds.push((entry.path(), name, size(&entry.path())));
            }
        }
        builds.sort();
        Ok(builds)
    };
    if file.try_lock().is_err() {
        pruned.before = measured()?.iter().map(|(_, _, bytes)| bytes).sum();
        pruned.after = pruned.before;
        pruned.busy = true;
        return Ok(pruned);
    }
    let held = InUse(file);
    let builds = measured()?;
    pruned.before = builds.iter().map(|(_, _, bytes)| bytes).sum();
    pruned.after = pruned.before;
    let mut failure = None;
    for (directory, name, bytes) in builds {
        if !stale(&name, current) {
            continue;
        }
        match fs::remove_dir_all(&directory) {
            Ok(()) => {
                pruned.after -= bytes;
                pruned.removed += 1;
            }
            Err(error) => {
                failure.get_or_insert((directory, error));
            }
        }
    }
    drop(held);
    if let Some((directory, error)) = failure {
        bail!("The Swift built-ins' old build {} can't be removed: {error}", directory.display());
    }
    Ok(pruned)
}

/// Whether the build directory `name` is an older CLI's, or another build of `current`'s version.
fn stale(name: &str, current: &str) -> bool {
    let Some(helpers) = helpers(name) else {
        return false;
    };
    if helpers == current {
        return false;
    }
    match (identity_version(helpers), identity_version(current)) {
        (Some(theirs), Some(ours)) if theirs == ours => true,
        (Some(theirs), Some(ours)) => match (release(theirs), release(ours)) {
            (Some(theirs), Some(ours)) => theirs < ours,
            _ => false,
        },
        _ => false,
    }
}

/// The helper set a build directory's name names, `<version>-<digest>` before `-<toolchain>`, or `None` for a name
/// that isn't a build directory's.
fn helpers(name: &str) -> Option<&str> {
    let (helpers, toolchain) = name.rsplit_once('-')?;
    (hexadecimal(toolchain, TOOLCHAIN_DIGITS) && identity_version(helpers).is_some()).then_some(helpers)
}

/// The per-user cache and the helper set's identity, when `helpers` is a set the CLI unpacked there
/// (`<cache>/helpers/<version>-<digest>`); `None` for any other directory, such as one `PROJECTIONS_COLLECTOR_ASSETS`
/// names.
pub(crate) fn unpacked(helpers: &Path) -> Option<(PathBuf, String)> {
    let identity = helpers.file_name()?.to_str()?;
    let parent = helpers.parent()?;
    (parent.file_name()? == "helpers" && identity_version(identity).is_some())
        .then(|| parent.parent().map(|base| (base.to_path_buf(), identity.to_owned())))
        .flatten()
}

/// The CLI version a helper set's identity, `<version>-<digest>`, starts with.
fn identity_version(identity: &str) -> Option<&str> {
    let (version, digest) = identity.rsplit_once('-')?;
    (hexadecimal(digest, HELPER_DIGITS) && !version.is_empty()).then_some(version)
}

fn hexadecimal(text: &str, digits: usize) -> bool {
    text.len() == digits && text.bytes().all(|byte| byte.is_ascii_hexdigit())
}

/// A version's release, `major.minor.patch` before any pre-release or build suffix.
fn release(version: &str) -> Option<(u64, u64, u64)> {
    let core = version.split(['-', '+']).next()?;
    let mut parts = core.split('.').map(str::parse::<u64>);
    let parsed = (parts.next()?.ok()?, parts.next()?.ok()?, parts.next()?.ok()?);
    parts.next().is_none().then_some(parsed)
}

/// The bytes of the files under `path`, links counted as themselves and never followed.
fn size(path: &Path) -> u64 {
    let Ok(metadata) = fs::symlink_metadata(path) else {
        return 0;
    };
    if !metadata.is_dir() {
        return metadata.len();
    }
    fs::read_dir(path)
        .map(|entries| entries.flatten().map(|entry| size(&entry.path())).sum())
        .unwrap_or(0)
}

#[cfg(test)]
mod tests {
    use super::{BUILDS, Pruned, in_use, prune, stale};
    use std::fs;

    const DIGEST: &str = "0123456789abcdef0123456789abcdef";
    const OTHER: &str = "fedcba9876543210fedcba9876543210";
    const TOOLCHAIN: &str = "00112233aabbccdd";
    const NEWER_TOOLCHAIN: &str = "99887766ffeeddcc";

    fn build(base: &std::path::Path, name: &str) {
        let directory = base.join(BUILDS).join(name).join("release");
        fs::create_dir_all(&directory).unwrap();
        fs::write(directory.join("swift-public-api"), b"program").unwrap();
    }

    #[test]
    fn removes_older_clis_builds_and_keeps_this_ones_and_newer_ones() {
        let base = tempfile::tempdir().unwrap();
        let current = format!("0.14.0-{DIGEST}");
        let kept = [
            format!("{current}-{TOOLCHAIN}"),
            format!("{current}-{NEWER_TOOLCHAIN}"),
            format!("0.15.0-{OTHER}-{TOOLCHAIN}"),
            "notes".to_owned(),
        ];
        let removed = [
            format!("0.13.2-{OTHER}-{TOOLCHAIN}"),
            format!("0.9.0-{DIGEST}-{NEWER_TOOLCHAIN}"),
            format!("0.14.0-{OTHER}-{TOOLCHAIN}"),
        ];
        for name in kept.iter().chain(&removed) {
            build(base.path(), name);
        }
        let pruned = prune(base.path(), &current).unwrap();
        assert_eq!(pruned.removed, removed.len());
        assert_eq!(pruned.before, 7 * 6);
        assert_eq!(pruned.after, 7 * 3);
        assert!(!pruned.busy);
        let mut left: Vec<_> = fs::read_dir(base.path().join(BUILDS))
            .unwrap()
            .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|name| name != ".lock")
            .collect();
        left.sort();
        let mut expected = kept.to_vec();
        expected.sort();
        assert_eq!(left, expected);
    }

    #[test]
    fn leaves_the_builds_alone_while_a_run_uses_them() {
        let base = tempfile::tempdir().unwrap();
        let old = format!("0.13.0-{OTHER}-{TOOLCHAIN}");
        build(base.path(), &old);
        let running = in_use(&base.path().join(BUILDS)).unwrap();
        let pruned = prune(base.path(), &format!("0.14.0-{DIGEST}")).unwrap();
        assert!(pruned.busy);
        assert_eq!(pruned.removed, 0);
        assert!(base.path().join(BUILDS).join(&old).is_dir());
        drop(running);
        assert_eq!(prune(base.path(), &format!("0.14.0-{DIGEST}")).unwrap().removed, 1);
    }

    #[test]
    fn a_cache_without_builds_is_left_as_it_is() {
        let base = tempfile::tempdir().unwrap();
        let pruned = prune(base.path(), &format!("0.14.0-{DIGEST}")).unwrap();
        assert_eq!(
            pruned,
            Pruned {
                path: base.path().join(BUILDS),
                ..Pruned::default()
            }
        );
        assert!(!base.path().join(BUILDS).exists());
    }

    #[test]
    fn only_a_helper_set_the_cli_unpacked_has_a_per_user_cache_around_it() {
        use super::unpacked;
        use std::path::Path;
        let set = format!("0.14.0-{DIGEST}");
        assert_eq!(
            unpacked(&Path::new("/cache/projections/helpers").join(&set)),
            Some((Path::new("/cache/projections").to_path_buf(), set))
        );
        assert_eq!(unpacked(Path::new("/tmp/projections-assets")), None);
        assert_eq!(unpacked(Path::new("/opt/helpers/custom")), None);
    }

    #[cfg(unix)]
    #[test]
    fn the_build_directories_are_private_and_never_a_link() {
        use super::private_directory;
        use std::os::unix::fs::PermissionsExt;
        let base = tempfile::tempdir().unwrap();
        let builds = base.path().join(BUILDS);
        // Mode 700, where the umask alone would leave them readable and enterable by anyone.
        private_directory(&builds.join("0.14.0-build")).unwrap();
        for directory in [builds.clone(), builds.join("0.14.0-build")] {
            assert_eq!(
                fs::metadata(&directory).unwrap().permissions().mode() & 0o777,
                0o700,
                "{}",
                directory.display()
            );
        }
        fs::set_permissions(&builds, fs::Permissions::from_mode(0o777)).unwrap();
        assert!(private_directory(&builds).is_err());
        let elsewhere = tempfile::tempdir().unwrap();
        let link = base.path().join("linked");
        std::os::unix::fs::symlink(elsewhere.path(), &link).unwrap();
        assert!(private_directory(&link).is_err());
    }

    #[test]
    fn a_pre_release_is_compared_by_its_release() {
        let current = format!("0.14.0-rc.1-{DIGEST}");
        assert!(stale(&format!("0.13.9-dev.2-{OTHER}-{TOOLCHAIN}"), &current));
        assert!(stale(&format!("0.14.0-rc.1-{OTHER}-{TOOLCHAIN}"), &current));
        assert!(!stale(&format!("0.14.0-{OTHER}-{TOOLCHAIN}"), &current));
        assert!(!stale(&format!("0.14.0-rc.1-{DIGEST}-{TOOLCHAIN}"), &current));
        assert!(!stale(&format!("0.13.0-{OTHER}"), &current));
    }
}
