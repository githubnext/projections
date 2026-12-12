//! The module cache the runner gives Go extractions (Projections' own, trimmed to
//! a budget), filled from the user's own before the network.

use super::user_setting;
use anyhow::Result;
use projections_extractor_sdk::{Context, TOOLCHAIN_CACHES, slashed};
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicU64, Ordering};

/// Whether `variable` names a toolchain cache the runner keeps (Projections' own,
/// trimmed to a budget) rather than one the user set and granted: the runner lists
/// it in [`TOOLCHAIN_CACHES`].
pub(crate) fn runner_cache(cx: &Context, variable: &str) -> bool {
    cx.environment(&[])
        .get(TOOLCHAIN_CACHES)
        .is_some_and(|names| names.split(',').any(|name| name == variable))
}

/// Fills the runner's module cache from the user's own (where `go env GOMODCACHE`
/// puts it for their Go configuration) for a run in `run_env`, its whole
/// environment but the `GOPROXY` this returns: that the run's Go reads the
/// downloads in the user's cache as a `file://` module proxy, ahead of the
/// `GOPROXY` it would use otherwise (`go env GOPROXY` in `run_env`). A module
/// already downloaded is copied from disk; any other comes as it would have, and
/// the variables that decide how (`GOPRIVATE`, `GONOPROXY`, `GONOSUMDB`,
/// `GOSUMDB`, `GOFLAGS`, `.netrc` or `GOAUTH`) are left alone, so a private
/// module is still fetched directly. The checksum database records the user's
/// cache holds are linked into the runner's ([`link_checksums`]), so a checksum
/// verified before is not asked for again. `None` when the user has no module
/// cache downloads to read.
pub(crate) fn seed(
    cx: &Context,
    cwd: &Path,
    executable: &str,
    env: &BTreeMap<String, String>,
    run_env: &BTreeMap<String, String>,
) -> Result<Option<String>> {
    let Some(user) = user_setting(cx, cwd, executable, env, "GOMODCACHE")? else {
        return Ok(None);
    };
    let downloads = Path::new(&user).join("cache").join("download");
    let runner = run_env.get("GOMODCACHE");
    if runner == Some(&user) || !downloads.is_dir() {
        return Ok(None);
    }
    if let Some(runner) = runner {
        link_checksums(
            &downloads.join("sumdb"),
            &Path::new(runner).join("cache").join("download").join("sumdb"),
        );
    }
    let argv = [executable.to_owned(), "env".into(), "GOPROXY".into()];
    let proxy = cx.run(cwd, &argv, None, run_env)?.stdout;
    let proxy = proxy.trim();
    Ok((!proxy.is_empty()).then(|| format!("{},{proxy}", file_url(&downloads))))
}

/// Links each file below `from`, the checksum database records Go cached in the
/// user's module cache (lookups and tiles, which it reads before asking the
/// database and never rewrites), to the same place below `to` where it is
/// missing, or copies it where it can't be linked. Go reads a module proxy's
/// checksum records only when the proxy says it serves them, which a module
/// cache doesn't. Best effort: a record not linked is only asked for again.
fn link_checksums(from: &Path, to: &Path) {
    for entry in fs::read_dir(from).into_iter().flatten().flatten() {
        let (source, target) = (entry.path(), to.join(entry.file_name()));
        let Ok(metadata) = fs::symlink_metadata(&source) else { continue };
        if metadata.is_dir() {
            link_checksums(&source, &target);
        } else if metadata.is_file() && fs::symlink_metadata(&target).is_err() && fs::create_dir_all(to).is_ok() {
            let _ = link_or_copy(&source, &target);
        }
    }
}

/// Links `target` to `source`, or where it can't be linked publishes a copy of it there, never writing to a `target`
/// that exists: another cell may have just linked it, so writing to it would write to the user's own record. A copy
/// is made privately beside `target` first ([`staging`]), then linked into place whole.
pub(crate) fn link_or_copy(source: &Path, target: &Path) -> std::io::Result<()> {
    match fs::hard_link(source, target) {
        Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => {
            let (staged, mut file) = staging(target)?;
            let published = std::io::copy(&mut fs::File::open(source)?, &mut file)
                .and_then(|_| file.sync_all())
                .and_then(|()| fs::hard_link(&staged, target));
            drop(file);
            let _ = fs::remove_file(&staged);
            match published {
                Err(error) if error.kind() != std::io::ErrorKind::AlreadyExists => Err(error),
                _ => Ok(()),
            }
        }
        _ => Ok(()),
    }
}

/// A new file beside `target`, created exclusively and named for this call alone, so no other copy writes to it.
pub(crate) fn staging(target: &Path) -> std::io::Result<(PathBuf, fs::File)> {
    static NEXT: AtomicU64 = AtomicU64::new(0);
    let name = target.file_name().unwrap_or_default().to_string_lossy();
    loop {
        let call = NEXT.fetch_add(1, Ordering::Relaxed);
        let staged = target.with_file_name(format!(".{name}.{}-{call}.projections-copy", std::process::id()));
        match fs::OpenOptions::new().write(true).create_new(true).open(&staged) {
            Ok(file) => return Ok((staged, file)),
            Err(error) if error.kind() == std::io::ErrorKind::AlreadyExists => continue,
            Err(error) => return Err(error),
        }
    }
}

/// `path` as a `file://` URL Go reads a module proxy from: `/`-separated, a Windows
/// drive after a third slash, and every byte but unreserved ones percent-encoded,
/// `,` and `|` (`GOPROXY`'s separators) included.
pub(crate) fn file_url(path: &Path) -> String {
    let text = slashed(path);
    let mut url = String::from(if text.starts_with('/') { "file://" } else { "file:///" });
    for byte in text.bytes() {
        if byte.is_ascii_alphanumeric() || b"/-._~:".contains(&byte) {
            url.push(char::from(byte));
        } else {
            url.push_str(&format!("%{byte:02X}"));
        }
    }
    url
}
