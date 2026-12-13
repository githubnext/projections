use super::*;
use std::time::{Duration, SystemTime};

/// Trims as [`trim`] does, again while it finds the cache busy, for up to ten seconds. A child another test
/// thread forks holds a copy of every descriptor this process had open, and so its locks, until it execs: a lock
/// a test released can still be held for a moment.
fn settled(kind: &Kind, base: &Path, budget: u64) -> Trimmed {
    let deadline = std::time::Instant::now() + Duration::from_secs(10);
    loop {
        let trimmed = trim(kind, base, budget, true).unwrap();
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
fn a_module_cache_the_user_set_and_granted_is_theirs_and_others_are_listed() {
    let base = tempfile::tempdir().unwrap();
    let mut environment = BTreeMap::from([
        ("GOCACHE".to_owned(), "/home/me/.cache/go-build".to_owned()),
        ("GOMODCACHE".to_owned(), "/ci/modules".to_owned()),
    ]);
    let lease = Lease::acquire(Some(base.path()), &mut environment);
    assert_eq!(environment["GOMODCACHE"], "/ci/modules");
    assert_eq!(environment["GOCACHE"], GO.path(base.path()).to_string_lossy());
    assert_eq!(environment[TOOLCHAIN_CACHES], "GOCACHE");
    drop(lease);
    let mut environment = BTreeMap::from([(TOOLCHAIN_CACHES.to_owned(), "GOMODCACHE".to_owned())]);
    let lease = Lease::acquire(Some(base.path()), &mut environment);
    assert_eq!(environment["GOMODCACHE"], GO_MODULES.path(base.path()).to_string_lossy());
    assert_eq!(environment[TOOLCHAIN_CACHES], "GOCACHE,GOMODCACHE");
    drop(lease);
    // Without a cache it can use, Go uses the user's own module cache rather than download every module again
    // into a private one per extraction.
    let temporary = tempfile::tempdir().unwrap();
    let mut environment = BTreeMap::from([("TMPDIR".to_owned(), temporary.path().to_string_lossy().into_owned())]);
    let _lease = Lease::acquire(None, &mut environment);
    assert!(!environment.contains_key("GOMODCACHE"));
    assert!(!environment.contains_key(TOOLCHAIN_CACHES));
    assert_eq!(environment["GOCACHE"], temporary.path().join("go-build").to_string_lossy());
}

/// A module version in the module cache `cache` as Go leaves it, read-only: its extracted directory holding
/// `bytes` bytes, last used `age` seconds ago, and its download (a 100-byte `.zip`, a `.ziphash`, `.mod` and
/// `.info`). Returns the directory.
#[cfg(unix)]
fn module(cache: &Path, path: &str, version: &str, bytes: usize, age: u64) -> PathBuf {
    let downloads = cache.join("cache/download").join(path).join("@v");
    fs::create_dir_all(&downloads).unwrap();
    fs::write(downloads.join(format!("{version}.zip")), vec![0u8; 100]).unwrap();
    for extension in ["ziphash", "mod", "info"] {
        fs::write(downloads.join(format!("{version}.{extension}")), "").unwrap();
    }
    let directory = cache.join(format!("{path}@{version}"));
    fs::create_dir_all(directory.join("sub")).unwrap();
    fs::write(directory.join("sub/source.go"), vec![0u8; bytes]).unwrap();
    let used = SystemTime::now() - Duration::from_secs(age);
    fs::File::open(&directory).unwrap().set_modified(used).unwrap();
    read_only(&directory);
    directory
}

#[cfg(unix)]
fn read_only(path: &Path) {
    if path.is_dir() {
        for entry in fs::read_dir(path).unwrap() {
            read_only(&entry.unwrap().path());
        }
    }
    let mut permissions = fs::metadata(path).unwrap().permissions();
    permissions.set_readonly(true);
    fs::set_permissions(path, permissions).unwrap();
}

// Go's module cache is read-only through directory permissions, which Windows doesn't have.
#[cfg(unix)]
#[test]
fn trimming_the_module_cache_removes_whole_least_recently_used_versions_read_only_as_they_are() {
    let base = tempfile::tempdir().unwrap();
    let cache = GO_MODULES.path(base.path());
    let oldest = module(&cache, "example.test/heavy", "v1.0.0", 900, 4000);
    let older = module(&cache, "example.test/heavy", "v1.1.0", 900, 3000);
    // Used recently, though downloaded first: the Go helper marked it.
    let used = module(&cache, "example.test/!light", "v1.0.0", 900, 10);
    // A download Go hasn't extracted, and a version control checkout.
    let download = cache.join("cache/download/example.test/heavy/@v/v1.2.0.zip");
    fs::write(&download, vec![0u8; 100]).unwrap();
    let downloaded = SystemTime::now() - Duration::from_secs(5000);
    fs::File::options()
        .write(true)
        .open(&download)
        .unwrap()
        .set_modified(downloaded)
        .unwrap();
    // What Go was downloading when it was killed: removed as one entry, being old.
    let abandoned = cache.join("cache/download/example.test/heavy/@v/v1.3.0.zip123456.tmp");
    fs::write(&abandoned, vec![0u8; 100]).unwrap();
    fs::File::options()
        .write(true)
        .open(&abandoned)
        .unwrap()
        .set_modified(downloaded)
        .unwrap();
    // What the Go extractors were copying from the user's cache when they were stopped, and an old checksum record.
    let staged = cache.join("cache/download/example.test/heavy/@v/.v1.0.0.zip.1-0.projections-copy");
    let record = cache.join("cache/download/sumdb/sum.golang.org/lookup/example.test/old@v1.0.0");
    fs::create_dir_all(record.parent().unwrap()).unwrap();
    for file in [&staged, &record] {
        fs::write(file, vec![0u8; 100]).unwrap();
        fs::File::options()
            .write(true)
            .open(file)
            .unwrap()
            .set_modified(downloaded)
            .unwrap();
    }
    // What a trim stopped halfway left out of Go's sight: removed first.
    let evicted = cache.join("cache/evicting/42-0");
    fs::create_dir_all(evicted.join("sub")).unwrap();
    fs::write(evicted.join("sub/source.go"), vec![0u8; 100]).unwrap();
    read_only(&evicted);
    let checkout = cache.join("cache/vcs/0123abcd");
    fs::create_dir_all(&checkout).unwrap();
    fs::write(checkout.join("HEAD"), vec![0u8; 400]).unwrap();
    fs::write(cache.join("cache/vcs/0123abcd.info"), "").unwrap();
    fs::File::open(&checkout)
        .unwrap()
        .set_modified(SystemTime::now() - Duration::from_secs(3500))
        .unwrap();
    // 3000 bytes of extracted versions and zips, 100 each of a download, an abandoned one, a staged copy, a checksum
    // record and an eviction, 400 of a checkout: down to 1500 of 2000.
    assert_eq!(size(&GO_MODULES, &cache), 3900);
    let trimmed = settled(&GO_MODULES, base.path(), 2000);
    assert_eq!(
        (trimmed.before, trimmed.after, trimmed.removed, trimmed.busy),
        (3900, 1000, 8, false)
    );
    let downloads = cache.join("cache/download/example.test/heavy/@v");
    for gone in [&oldest, &older, &checkout, &abandoned, &staged, &record, &evicted] {
        assert!(!gone.exists(), "{}", gone.display());
    }
    // Nothing is left being evicted.
    assert_eq!(fs::read_dir(cache.join("cache/evicting")).unwrap().count(), 0);
    for extension in ["zip", "ziphash"] {
        assert!(!downloads.join(format!("v1.0.0.{extension}")).exists());
    }
    assert!(!downloads.join("v1.2.0.zip").exists());
    // What resolves the module graph stays, as does the version used last.
    assert!(downloads.join("v1.0.0.mod").exists() && downloads.join("v1.0.0.info").exists());
    assert!(used.join("sub/source.go").exists());
    assert!(cache.join("cache/download/example.test/!light/@v/v1.0.0.zip").exists());
    let again = settled(&GO_MODULES, base.path(), 2000);
    assert_eq!((again.before, again.removed), (1000, 0));
    // The temporary directory goes too, read-only versions and all.
    crate::runtime::remove_tree(&cache);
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
    let trimmed = settled(&GO, base.path(), 700);
    assert_eq!(
        (trimmed.before, trimmed.after, trimmed.removed, trimmed.busy),
        (1000, 300, 2, false)
    );
    assert!(!oldest.exists() && !older.exists());
    assert!(newer.exists() && newest.exists() && readme.exists());
    // Within its budget, nothing goes.
    let again = settled(&GO, base.path(), 700);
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
    let trimmed = settled(&GO, base.path(), 10);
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
            trimmed = settled(&GO, base.path(), 10);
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
    assert_eq!(doctor_items(Ok(empty.path().to_path_buf()), true).len(), KINDS.len());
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
