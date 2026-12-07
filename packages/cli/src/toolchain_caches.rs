//! Toolchain caches Projections owns. A toolchain an extractor runs, such as Go,
//! keeps what it builds in a cache that grows with every revision it sees: a
//! sweep compiles a slightly different dependency set for each one. So instead
//! of the user's own cache (Go's `~/.cache/go-build`), every extractor the
//! runner starts on this machine gets one in Projections' per-user cache
//! (`toolchains/<directory>`), named in the toolchain's variable (`GOCACHE`).
//! It is shared by every extraction and sweep, so repeat sweeps stay warm, and
//! it is trimmed, oldest files first, to a size budget between a sweep's
//! revisions and by `projections cache prune`.
//!
//! An extraction holds a [`Lease`] while it runs: a shared lock on the cache
//! (an OS file lock, so other Projections processes see it too) and a place in
//! this process's count of running extractions. A tool may read what it cached
//! moments ago (Go's `go list -export` names files in its cache that the Go
//! helper then reads), so trimming waits until no extraction in this process is
//! running, holds new ones back until it's done, and skips the cache when
//! another process's extraction holds it.
//!
//! Each cache is a [`Kind`]; Go's build cache is the only one so far, and NuGet's
//! packages or Cargo's target directories would be others.

use anyhow::{Context, Result, bail};
use serde_json::{Value, json};
use std::{
    collections::BTreeMap,
    fs,
    path::{Path, PathBuf},
    sync::{Condvar, Mutex},
    time::SystemTime,
};

/// One toolchain cache Projections keeps.
#[derive(Debug)]
pub struct Kind {
    /// Its key in the configuration's `toolchainCaches` and in reports: `go`.
    pub id: &'static str,
    /// How people name it: `Go build cache`.
    pub title: &'static str,
    /// Its directory under `toolchains/` in the per-user cache.
    pub directory: &'static str,
    /// The variable that points the toolchain at it.
    pub variable: &'static str,
    /// The variable that sets its budget in bytes.
    pub budget_variable: &'static str,
    /// Its budget in bytes unless configured.
    pub default_budget: u64,
}

/// Go's build cache (`GOCACHE`), budgeted 2 GiB by default.
pub const GO: Kind = Kind {
    id: "go",
    title: "Go build cache",
    directory: "go-build",
    variable: "GOCACHE",
    budget_variable: "PROJECTIONS_GO_CACHE_BYTES",
    default_budget: 2 * 1024 * 1024 * 1024,
};

/// Every toolchain cache Projections keeps.
pub const KINDS: [&Kind; 1] = [&GO];

/// A cache over its budget is trimmed to this share of it, so it isn't trimmed
/// again after every revision.
const TRIM_TO: (u64, u64) = (3, 4);

impl Kind {
    /// The cache's directory under the per-user cache `base`.
    pub fn path(&self, base: &Path) -> PathBuf {
        base.join("toolchains").join(self.directory)
    }

    fn lock_path(&self, base: &Path) -> PathBuf {
        base.join("toolchains").join(format!("{}.lock", self.directory))
    }

    /// The cache's budget in bytes and where it comes from: its variable, the
    /// user configuration's `toolchainCaches.<id>.budgetBytes`, or the default.
    pub fn budget(&self) -> Result<(u64, &'static str)> {
        if let Ok(value) = std::env::var(self.budget_variable) {
            let bytes = value
                .trim()
                .parse()
                .with_context(|| format!("{} must be a number of bytes, not {value:?}", self.budget_variable))?;
            return Ok((bytes, "environment"));
        }
        self.configured_budget(&crate::workspaces::config()?)
    }

    fn configured_budget(&self, config: &Value) -> Result<(u64, &'static str)> {
        let value = &config["toolchainCaches"][self.id]["budgetBytes"];
        if value.is_null() {
            return Ok((self.default_budget, "default"));
        }
        match value.as_u64() {
            Some(bytes) => Ok((bytes, "config")),
            None => bail!(
                "toolchainCaches.{}.budgetBytes in the user configuration must be a number of bytes, not {value}",
                self.id
            ),
        }
    }

    /// Where the budget comes from and how to change it, for reports.
    pub fn budget_source(&self, source: &str) -> String {
        match source {
            "environment" => format!("as {} sets", self.budget_variable),
            "config" => format!("as toolchainCaches.{}.budgetBytes in config.json sets", self.id),
            _ => format!(
                "by default; {} or toolchainCaches.{}.budgetBytes in config.json changes it",
                self.budget_variable, self.id
            ),
        }
    }
}

/// How many extractions this process is running with leases, and whether a
/// trim is waiting for them or running.
struct Gate {
    running: usize,
    trimming: bool,
}

static GATE: Mutex<Gate> = Mutex::new(Gate {
    running: 0,
    trimming: false,
});
static CHANGED: Condvar = Condvar::new();

/// An extraction's hold on the toolchain caches, released when dropped.
pub struct Lease {
    locks: Vec<fs::File>,
}

impl Lease {
    /// Points `environment`'s toolchain variables at Projections' caches under
    /// `base`, overriding anything granted, and holds them until dropped. Waits
    /// while this process trims them. Without a cache it can use (no `base`, or
    /// one it can't prepare or lock), a variable names a directory in the
    /// extraction's temporary directory (`TMPDIR`), removed with it, so the
    /// toolchain doesn't fall back on the user's own cache.
    pub fn acquire(base: Option<&Path>, environment: &mut BTreeMap<String, String>) -> Self {
        {
            let mut gate = GATE.lock().expect("toolchain cache gate");
            while gate.trimming {
                gate = CHANGED.wait(gate).expect("toolchain cache gate");
            }
            gate.running += 1;
        }
        let mut locks = Vec::new();
        for kind in KINDS {
            // Another process trimming holds the lock only briefly.
            let owned = base.and_then(|base| {
                let lock = prepare(kind, base).ok()?;
                lock.lock_shared().ok()?;
                Some((kind.path(base), lock))
            });
            let path = match owned {
                Some((path, lock)) => {
                    locks.push(lock);
                    Some(path)
                }
                None => environment.get("TMPDIR").map(|temporary| Path::new(temporary).join(kind.directory)),
            };
            match path {
                Some(path) => environment.insert(kind.variable.into(), path.to_string_lossy().into_owned()),
                None => environment.remove(kind.variable),
            };
        }
        Self { locks }
    }
}

impl Drop for Lease {
    fn drop(&mut self) {
        // The file locks go first, so a trim this wakes finds them released.
        self.locks.clear();
        let mut gate = GATE.lock().expect("toolchain cache gate");
        gate.running -= 1;
        CHANGED.notify_all();
    }
}

/// Creates the cache's directories, private to this user, and opens its lock file.
fn prepare(kind: &Kind, base: &Path) -> Result<fs::File> {
    crate::cache::private_directory(base)?;
    crate::cache::private_directory(&base.join("toolchains"))?;
    crate::cache::private_directory(&kind.path(base))?;
    Ok(fs::OpenOptions::new()
        .create(true)
        .truncate(false)
        .write(true)
        .open(kind.lock_path(base))?)
}

/// What trimming one cache did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Trimmed {
    pub id: &'static str,
    pub title: &'static str,
    pub path: PathBuf,
    pub budget: u64,
    /// Its size before and after, in bytes.
    pub before: u64,
    pub after: u64,
    /// The files removed.
    pub removed: usize,
    /// Whether another process's extraction was using it, so it was left alone.
    pub busy: bool,
}

impl Trimmed {
    pub fn to_json(&self) -> Value {
        json!({"id": self.id, "title": self.title, "path": self.path, "budget": self.budget,
            "before": self.before, "after": self.after, "removed": self.removed, "busy": self.busy})
    }
}

/// Trims every cache under `base` that is over its budget, for a sweep between
/// revisions. Never fails: a cache that can't be measured or trimmed now is
/// trimmed another time. Must not be called while this thread holds a [`Lease`].
pub fn maintain(base: &Path) {
    for kind in KINDS {
        if let Ok((budget, _)) = kind.budget()
            && kind.path(base).is_dir()
            && size(&kind.path(base)) > budget
        {
            let _ = trim(kind, base, budget, false);
        }
    }
}

/// Trims every cache under `base` to its budget, for `projections cache prune`.
pub fn prune(base: &Path) -> Result<Vec<Trimmed>> {
    KINDS
        .iter()
        .map(|kind| {
            let (budget, _) = kind.budget()?;
            trim(kind, base, budget, true)
        })
        .collect()
}

/// Removes the cache's oldest files until it holds at most three quarters of
/// `budget`, once no extraction in this process is running. Another thread
/// already trimming makes this one return at once, unless `wait`.
fn trim(kind: &Kind, base: &Path, budget: u64, wait: bool) -> Result<Trimmed> {
    let path = kind.path(base);
    let mut trimmed = Trimmed {
        id: kind.id,
        title: kind.title,
        path: path.clone(),
        budget,
        before: 0,
        after: 0,
        removed: 0,
        busy: false,
    };
    if !path.is_dir() {
        return Ok(trimmed);
    }
    let _turn = {
        let mut gate = GATE.lock().expect("toolchain cache gate");
        if gate.trimming && !wait {
            return Ok(trimmed);
        }
        while gate.trimming {
            gate = CHANGED.wait(gate).expect("toolchain cache gate");
        }
        gate.trimming = true;
        let turn = Turn;
        while gate.running > 0 {
            gate = CHANGED.wait(gate).expect("toolchain cache gate");
        }
        turn
    };
    let lock = prepare(kind, base)?;
    if lock.try_lock().is_err() {
        trimmed.before = size(&path);
        trimmed.after = trimmed.before;
        trimmed.busy = true;
        return Ok(trimmed);
    }
    let mut files = files(&path);
    trimmed.before = files.iter().map(|file| file.1).sum();
    trimmed.after = trimmed.before;
    if trimmed.before <= budget {
        return Ok(trimmed);
    }
    let target = budget / TRIM_TO.1 * TRIM_TO.0;
    files.sort_by(|a, b| a.2.cmp(&b.2).then_with(|| a.0.cmp(&b.0)));
    let mut failure = None;
    for (file, length, _) in files {
        if trimmed.after <= target {
            break;
        }
        match fs::remove_file(&file) {
            Ok(()) => {
                trimmed.after -= length;
                trimmed.removed += 1;
            }
            Err(error) => {
                failure.get_or_insert((file, error));
            }
        }
    }
    // A cache left over its budget because files couldn't be removed says why.
    if let Some((file, error)) = failure.filter(|_| trimmed.after > budget) {
        bail!(
            "The {} is {} bytes, over its budget of {budget}, because {} can't be removed: {error}",
            kind.title,
            trimmed.after,
            file.display()
        );
    }
    Ok(trimmed)
}

/// This thread's turn to trim, ended when dropped (however trimming ends).
struct Turn;

impl Drop for Turn {
    fn drop(&mut self) {
        let mut gate = GATE.lock().expect("toolchain cache gate");
        gate.trimming = false;
        CHANGED.notify_all();
    }
}

/// The cache's size in bytes: its files', links never followed.
pub fn size(path: &Path) -> u64 {
    files(path).iter().map(|file| file.1).sum()
}

/// The files a trim may remove, with their sizes and when they were last
/// modified: every file in a directory below the cache's own, where a toolchain
/// keeps its entries (Go: `00/` to `ff/`). Files in the cache's own directory
/// (Go's `README` and `trim.txt`) are kept.
fn files(path: &Path) -> Vec<(PathBuf, u64, SystemTime)> {
    let mut found = Vec::new();
    let mut pending: Vec<(PathBuf, usize)> = vec![(path.to_path_buf(), 0)];
    while let Some((directory, depth)) = pending.pop() {
        for entry in fs::read_dir(&directory).into_iter().flatten().flatten() {
            let Ok(metadata) = entry.metadata() else { continue };
            if metadata.is_dir() {
                pending.push((entry.path(), depth + 1));
            } else if metadata.is_file() && depth > 0 {
                found.push((entry.path(), metadata.len(), metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH)));
            }
        }
    }
    found
}

/// The doctor's items: each cache's size, budget and where it is. A cache that
/// doesn't exist yet is reported only when a definition runs a `toolchain`.
pub fn doctor_items(base: Result<PathBuf>, toolchain: bool) -> Vec<Value> {
    KINDS
        .iter()
        .filter(|kind| toolchain || base.as_ref().is_ok_and(|base| kind.path(base).is_dir()))
        .map(|kind| match (&base, kind.budget()) {
            (_, Err(error)) => doctor_item("fail", kind.title, format!("{error:#}")),
            (Err(error), _) => doctor_item("warn", kind.title, format!("{error:#}")),
            (Ok(base), Ok(budget)) => budget_item(kind, &kind.path(base), budget),
        })
        .collect()
}

fn doctor_item(status: &str, title: &str, message: String) -> Value {
    json!({"status": status, "title": title, "message": message})
}

/// The cache at `path` against its `budget` and where that comes from.
fn budget_item(kind: &Kind, path: &Path, (budget, source): (u64, &str)) -> Value {
    let size = size(path);
    let gib = crate::workspaces::gib;
    let budgeted = format!(
        "{} of its {} budget, {}, at {}",
        gib(size),
        gib(budget),
        kind.budget_source(source),
        path.display()
    );
    if size > budget {
        doctor_item(
            "warn",
            kind.title,
            format!("{budgeted}; over it until the next sweep trims it, or run projections cache prune"),
        )
    } else {
        doctor_item("pass", kind.title, budgeted)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::Duration;

    /// Trims as [`trim`] does, again while it finds the cache busy, for up to ten seconds. A child another test
    /// thread forks holds a copy of every descriptor this process had open, and so its locks, until it execs: a lock
    /// a test released can still be held for a moment.
    fn settled(base: &Path, budget: u64) -> Trimmed {
        let deadline = std::time::Instant::now() + Duration::from_secs(10);
        loop {
            let trimmed = trim(&GO, base, budget, true).unwrap();
            if !trimmed.busy || std::time::Instant::now() > deadline {
                return trimmed;
            }
            std::thread::sleep(Duration::from_millis(20));
        }
    }

    /// Writes `bytes` bytes to `name` in `cache`, last modified `age` seconds ago.
    fn entry(cache: &Path, name: &str, bytes: usize, age: u64) -> PathBuf {
        let file = cache.join(name);
        fs::create_dir_all(file.parent().unwrap()).unwrap();
        fs::write(&file, vec![0u8; bytes]).unwrap();
        let modified = SystemTime::now() - Duration::from_secs(age);
        fs::File::options().write(true).open(&file).unwrap().set_modified(modified).unwrap();
        file
    }

    #[test]
    fn an_extraction_gets_projections_cache_whatever_it_was_granted() {
        let base = tempfile::tempdir().unwrap();
        let mut environment = BTreeMap::from([("GOCACHE".to_owned(), "/home/me/.cache/go-build".to_owned())]);
        let lease = Lease::acquire(Some(base.path()), &mut environment);
        let path = GO.path(base.path());
        assert_eq!(environment["GOCACHE"], path.to_string_lossy());
        assert!(path.is_dir());
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            assert_eq!(fs::metadata(&path).unwrap().permissions().mode() & 0o777, 0o700);
        }
        drop(lease);
    }

    #[test]
    fn without_a_cache_it_can_use_an_extraction_gets_a_private_one_never_the_users() {
        let temporary = tempfile::tempdir().unwrap();
        let granted = || {
            BTreeMap::from([
                ("GOCACHE".to_owned(), "/home/me/.cache/go-build".to_owned()),
                ("TMPDIR".to_owned(), temporary.path().to_string_lossy().into_owned()),
            ])
        };
        let mut environment = granted();
        let lease = Lease::acquire(None, &mut environment);
        assert_eq!(environment["GOCACHE"], temporary.path().join("go-build").to_string_lossy());
        // Released before the next: a thread acquiring a lease while it holds one waits forever once another thread
        // starts trimming, which waits for this one's to be released.
        drop(lease);
        // A base that is a file can't hold the cache.
        let file = temporary.path().join("file");
        fs::write(&file, "").unwrap();
        let mut environment = granted();
        let _lease = Lease::acquire(Some(&file), &mut environment);
        assert_eq!(environment["GOCACHE"], temporary.path().join("go-build").to_string_lossy());
    }

    #[test]
    fn trimming_removes_the_oldest_entries_down_to_three_quarters_of_the_budget() {
        let base = tempfile::tempdir().unwrap();
        let cache = GO.path(base.path());
        let oldest = entry(&cache, "00/oldest-d", 400, 4000);
        let older = entry(&cache, "01/older-d", 300, 3000);
        let newer = entry(&cache, "02/newer-a", 200, 2000);
        let newest = entry(&cache, "03/newest-d", 100, 10);
        // The cache's own files stay, however old.
        let readme = entry(&cache, "README", 50, 9000);
        // 1000 bytes of entries against a budget of 700: down to 525.
        let trimmed = settled(base.path(), 700);
        assert_eq!(
            (trimmed.before, trimmed.after, trimmed.removed, trimmed.busy),
            (1000, 300, 2, false)
        );
        assert!(!oldest.exists() && !older.exists());
        assert!(newer.exists() && newest.exists() && readme.exists());
        // Within its budget, nothing goes.
        let again = settled(base.path(), 700);
        assert_eq!((again.before, again.after, again.removed), (300, 300, 0));
    }

    #[test]
    fn a_cache_another_process_is_extracting_with_is_left_alone() {
        let base = tempfile::tempdir().unwrap();
        let cache = GO.path(base.path());
        let file = entry(&cache, "00/entry-d", 1000, 4000);
        // What another process's lease holds: a shared lock on its own open file.
        let other = prepare(&GO, base.path()).unwrap();
        other.lock_shared().unwrap();
        let trimmed = trim(&GO, base.path(), 10, true).unwrap();
        assert!(trimmed.busy);
        assert!(file.exists());
        drop(other);
        let trimmed = settled(base.path(), 10);
        assert_eq!((trimmed.removed, trimmed.busy), (1, false));
    }

    #[test]
    fn trimming_waits_for_this_process_extractions_and_holds_new_ones_back() {
        let base = tempfile::tempdir().unwrap();
        let cache = GO.path(base.path());
        let file = entry(&cache, "00/entry-d", 1000, 4000);
        let mut environment = BTreeMap::new();
        let running = Lease::acquire(Some(base.path()), &mut environment);
        let order = std::sync::Arc::new(Mutex::new(Vec::new()));
        std::thread::scope(|scope| {
            let trimmer = scope.spawn(|| {
                let trimmed = trim(&GO, base.path(), 10, true).unwrap();
                order.lock().unwrap().push("trimmed");
                trimmed
            });
            std::thread::sleep(Duration::from_millis(200));
            // The running extraction can still read what it cached.
            assert!(file.exists());
            order.lock().unwrap().push("extracted");
            drop(running);
            // Trimmed only once the extraction is done; if a forked child still held its lock then, once it is
            // released.
            let mut trimmed = trimmer.join().unwrap();
            if trimmed.busy {
                trimmed = settled(base.path(), 10);
            }
            assert_eq!(trimmed.removed, 1);
        });
        assert_eq!(*order.lock().unwrap(), ["extracted", "trimmed"]);
        // Leases are granted again once it's done.
        let _again = Lease::acquire(Some(base.path()), &mut environment);
    }

    #[cfg(unix)]
    #[test]
    fn pruning_says_why_a_cache_stays_over_its_budget() {
        use std::os::unix::fs::PermissionsExt;
        // Root removes files from a read-only directory anyway.
        if unsafe { libc::geteuid() } == 0 {
            return;
        }
        let base = tempfile::tempdir().unwrap();
        let cache = GO.path(base.path());
        entry(&cache, "00/entry-d", 1000, 4000);
        fs::set_permissions(cache.join("00"), fs::Permissions::from_mode(0o500)).unwrap();
        let error = trim(&GO, base.path(), 10, true).unwrap_err().to_string();
        fs::set_permissions(cache.join("00"), fs::Permissions::from_mode(0o700)).unwrap();
        assert!(error.contains("over its budget of 10") && error.contains("entry-d"), "{error}");
    }

    #[test]
    fn the_doctor_shows_the_size_and_budget_and_warns_over_it() {
        let base = tempfile::tempdir().unwrap();
        let cache = GO.path(base.path());
        entry(&cache, "00/entry-d", 1000, 0);
        let within = budget_item(&GO, &cache, (2 * 1024 * 1024 * 1024, "default"));
        assert_eq!(within["status"], "pass");
        assert_eq!(within["title"], "Go build cache");
        let message = within["message"].as_str().unwrap();
        assert!(
            message.starts_with("0.0 GiB of its 2.0 GiB budget, by default; PROJECTIONS_GO_CACHE_BYTES"),
            "{message}"
        );
        assert!(message.ends_with(&cache.display().to_string()), "{message}");
        let over = budget_item(&GO, &cache, (100, "environment"));
        assert_eq!(over["status"], "warn");
        let message = over["message"].as_str().unwrap();
        assert!(message.contains("as PROJECTIONS_GO_CACHE_BYTES sets"), "{message}");
        assert!(message.contains("projections cache prune"), "{message}");
        // A cache not made yet is shown only when a definition runs a toolchain.
        let empty = tempfile::tempdir().unwrap();
        assert!(doctor_items(Ok(empty.path().to_path_buf()), false).is_empty());
        assert_eq!(doctor_items(Ok(empty.path().to_path_buf()), true).len(), 1);
    }

    #[test]
    fn the_budget_comes_from_the_configuration_or_the_default() {
        assert_eq!(GO.configured_budget(&json!({})).unwrap(), (2 * 1024 * 1024 * 1024, "default"));
        let config = json!({"toolchainCaches": {"go": {"budgetBytes": 1_000_000}}});
        assert_eq!(GO.configured_budget(&config).unwrap(), (1_000_000, "config"));
        let invalid = json!({"toolchainCaches": {"go": {"budgetBytes": "2GB"}}});
        assert!(
            GO.configured_budget(&invalid)
                .unwrap_err()
                .to_string()
                .contains("toolchainCaches.go.budgetBytes")
        );
    }
}
