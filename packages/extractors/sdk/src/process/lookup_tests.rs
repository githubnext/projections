//! How the SDK's runner finds a tool named without a directory.

use super::{Lookup, untrusted_name};
use crate::programs::path_of;
use std::collections::BTreeMap;
use std::fs;
use std::path::{Path, PathBuf};

/// A program `name` in `directory`, made with the directory, that runs on Unix.
fn program(directory: &Path, name: &str) -> PathBuf {
    fs::create_dir_all(directory).unwrap();
    let file = directory.join(name);
    fs::write(&file, "#!/bin/sh\nexit 0\n").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
    }
    file
}

/// A checkout at `directory`: a `.git` Git takes for a checkout's.
#[cfg(unix)]
fn checkout_in(directory: &Path) {
    let dot_git = directory.join(".git");
    fs::create_dir_all(dot_git.join("objects")).unwrap();
    fs::create_dir_all(dot_git.join("refs")).unwrap();
    fs::write(dot_git.join("HEAD"), "ref: refs/heads/main\n").unwrap();
}

fn lookup(trusted: bool, repository: &[&Path]) -> Lookup {
    Lookup {
        trusted,
        repository: repository.iter().map(|path| path.to_path_buf()).collect(),
    }
}

fn path(directories: &[&Path]) -> BTreeMap<String, String> {
    let joined = std::env::join_paths(directories).unwrap();
    BTreeMap::from([("PATH".to_owned(), joined.to_string_lossy().into_owned())])
}

#[test]
fn the_path_a_child_sees_is_the_last_spelling_on_windows_and_only_path_elsewhere() {
    let both = BTreeMap::from([("PATH".to_owned(), "a".to_owned()), ("Path".to_owned(), "b".to_owned())]);
    assert_eq!(path_of(&both, true).unwrap(), "b");
    assert_eq!(path_of(&both, false).unwrap(), "a");
    let only = BTreeMap::from([("Path".to_owned(), "b".to_owned())]);
    assert_eq!(path_of(&only, false), None);
    assert_eq!(path_of(&only, true).unwrap(), "b");
}

#[test]
fn under_trust_a_program_with_a_directory_runs_as_written() {
    let found = lookup(true, &[])
        .find_on("./gradlew", Path::new("."), &BTreeMap::new(), false)
        .unwrap();
    assert_eq!(found.program, Path::new("./gradlew"));
    assert!(found.environment.is_empty());
}

#[cfg(unix)]
#[test]
fn without_trust_a_program_named_by_a_path_runs_only_outside_the_repository() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let (checkout, tools, elsewhere) = (base.join("checkout"), base.join("tools"), base.join("elsewhere"));
    checkout_in(&checkout);
    fs::create_dir_all(&elsewhere).unwrap();
    let planted = program(&checkout.join("bin"), "tool");
    let installed = program(&tools, "tool");
    std::os::unix::fs::symlink(&planted, tools.join("linked")).unwrap();
    let (untrusted, trusted) = (lookup(false, &[&checkout]), lookup(true, &[&checkout]));
    let inside = "is inside the examined repository or the directory it runs in, where a program never runs from without --trust";
    let checked = |named: &str, cwd: &Path| untrusted.find_on(named, cwd, &BTreeMap::new(), false);
    // Inside the repository however it's named: relative, absolute, through `..` from outside, or through a link.
    let named = [
        ("bin/tool".to_owned(), checkout.clone()),
        (planted.to_string_lossy().into_owned(), elsewhere.clone()),
        ("../checkout/bin/tool".to_owned(), elsewhere.clone()),
        (tools.join("linked").to_string_lossy().into_owned(), elsewhere.clone()),
    ];
    for (named, cwd) in &named {
        let error = checked(named, cwd).err().unwrap();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{named}");
        assert!(error.to_string().contains(inside), "{named}: {error}");
        // Under trust, it runs as written.
        assert_eq!(
            trusted.find_on(named, cwd, &BTreeMap::new(), false).unwrap().program,
            Path::new(named)
        );
    }
    // Outside, it runs by the absolute path checked, named absolutely or from where it runs.
    let named = installed.to_string_lossy().into_owned();
    assert_eq!(checked(&named, &checkout).unwrap().program, installed);
    assert_eq!(checked("../tools/./tool", &elsewhere).unwrap().program, installed);
    // One that can't run isn't started either.
    let error = checked("../tools/absent", &elsewhere).err().unwrap();
    assert!(error.to_string().contains("isn't a program that can run here"), "{error}");
}

#[cfg(unix)]
#[test]
fn without_trust_a_tool_is_never_started_from_this_process_s_directory_even_outside_any_checkout() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    // This process's directory: a copy of the repository's files with no `.git`, as when a program comes from another
    // revision.
    let (repository, here, elsewhere) = (base.join("repository"), base.join("here"), base.join("elsewhere"));
    checkout_in(&repository);
    fs::create_dir_all(&elsewhere).unwrap();
    let planted = program(&here, "tool");
    assert!(!crate::programs::in_checkout(&here), "{} is in a checkout", here.display());
    let untrusted = lookup(false, &[&repository]);
    let named = planted.to_string_lossy().into_owned();
    let on_path = path(&[&here]);
    let find = |program: &str, here: Option<&Path>| untrusted.find_here(program, &elsewhere, &on_path, None, false, here);
    let error = find(&named, Some(&here)).err().unwrap();
    assert!(
        error
            .to_string()
            .contains("is inside the examined repository or the directory it runs in"),
        "{error}"
    );
    assert!(find("tool", Some(&here)).is_err());
    // From anywhere else, it is outside, and runs.
    assert_eq!(find(&named, None).unwrap().program, planted);
    assert_eq!(find("tool", None).unwrap().program, planted);
}

#[cfg(unix)]
#[test]
fn without_trust_a_path_s_links_are_followed_before_its_dot_dot_as_the_system_follows_them() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (repository, tools, elsewhere) = (base.join("repository"), base.join("tools"), base.join("elsewhere"));
    fs::create_dir_all(&elsewhere).unwrap();
    fs::create_dir_all(repository.join("bin").join("sub")).unwrap();
    // `tools/link` leads to `tools/versions/bin`, so `tools/link/../python` is `tools/versions/python`, which runs; the
    // `tools/python` its text names isn't there.
    fs::create_dir_all(tools.join("versions").join("bin")).unwrap();
    let kernels = program(&tools.join("versions"), "python");
    std::os::unix::fs::symlink(tools.join("versions").join("bin"), tools.join("link")).unwrap();
    let untrusted = lookup(false, &[&repository]);
    let find = |named: &Path| untrusted.find_on(&named.to_string_lossy(), &elsewhere, &BTreeMap::new(), false);
    assert_eq!(find(&tools.join("link").join("..").join("python")).unwrap().program, kernels);
    // Where the file the system opens is the repository's, though the text names one outside it, it is refused.
    program(&repository.join("bin"), "python");
    std::os::unix::fs::symlink(repository.join("bin").join("sub"), tools.join("into")).unwrap();
    program(&tools, "python");
    let error = find(&tools.join("into").join("..").join("python")).err().unwrap();
    assert!(error.to_string().contains("is inside the examined repository"), "{error}");
    // A path whose last step isn't a name doesn't run.
    assert!(find(&tools.join("versions").join("..")).is_err());
}

#[test]
fn without_trust_a_batch_file_named_by_a_path_never_finds_its_commands_in_the_repository() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (checkout, machine, elsewhere) = (base.join("checkout"), base.join("machine"), base.join("elsewhere"));
    fs::create_dir_all(checkout.join("bin")).unwrap();
    fs::create_dir_all(&elsewhere).unwrap();
    let batch = program(&machine, "tool.CMD");
    let named = batch.to_string_lossy().into_owned();
    // The repository's directory, the one it runs in and a relative one are all left off the batch file's PATH.
    let environment = path(&[&checkout.join("bin"), &elsewhere, &machine, Path::new("relative")]);
    let untrusted = lookup(false, &[&checkout]);
    let found = untrusted.find_on(&named, &elsewhere, &environment, true).unwrap();
    assert_eq!(found.program, batch);
    assert_eq!(
        found.environment,
        [
            ("NoDefaultCurrentDirectoryInExePath".to_owned(), "1".to_owned()),
            ("PATH".to_owned(), machine.to_string_lossy().into_owned()),
        ]
    );
    // Elsewhere, it isn't a batch file.
    assert!(
        untrusted
            .find_on(&named, &elsewhere, &environment, false)
            .unwrap()
            .environment
            .is_empty()
    );
}

#[cfg(windows)]
#[test]
fn on_windows_without_trust_a_path_into_the_repository_in_another_case_is_refused() {
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let (checkout, elsewhere) = (base.join("Checkout"), base.join("elsewhere"));
    fs::create_dir_all(&elsewhere).unwrap();
    let planted = program(&checkout.join("bin"), "tool.exe");
    let folded = planted.to_string_lossy().to_uppercase();
    let error = lookup(false, &[&checkout])
        .find_on(&folded, &elsewhere, &BTreeMap::new(), true)
        .err()
        .unwrap();
    assert!(error.to_string().contains("is inside the examined repository"), "{error}");
}

#[cfg(unix)]
#[test]
fn without_trust_a_tool_is_never_one_the_repository_or_a_relative_entry_holds() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (checkout, machine) = (base.join("checkout"), base.join("machine"));
    checkout_in(&checkout);
    program(&checkout.join("bin"), "node");
    let installed = program(&machine, "node");
    let untrusted = lookup(false, &[&checkout]);
    // The checkout's `bin` first on PATH, by its absolute path: the machine's.
    let both = path(&[&checkout.join("bin"), &machine]);
    assert_eq!(untrusted.find_on("node", &checkout, &both, false).unwrap().program, installed);
    let planted = path(&[&checkout.join("bin")]);
    let error = untrusted.find_on("node", &checkout, &planted, false).err().unwrap();
    assert!(error.to_string().contains("without --trust"), "{error}");
    // Nor where it runs, or the checkout that is in, though the request names no repository.
    fs::create_dir_all(checkout.join("sub")).unwrap();
    assert!(lookup(false, &[]).find_on("node", &checkout.join("sub"), &planted, false).is_err());
    // A relative entry, which would be read from where the tool runs, is never searched.
    let relative = BTreeMap::from([("PATH".to_owned(), "bin".to_owned())]);
    assert!(untrusted.find_on("node", &checkout, &relative, false).is_err());
}

#[cfg(unix)]
#[test]
fn under_trust_a_tool_is_found_in_the_repository_but_never_through_a_relative_entry() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let checkout = base.join("checkout");
    checkout_in(&checkout);
    let own = program(&checkout.join("bin"), "node");
    let trusted = lookup(true, &[&checkout]);
    let found = trusted.find_on("node", &checkout, &path(&[&checkout.join("bin")]), false).unwrap();
    assert_eq!(found.program, own);
    assert!(found.environment.is_empty());
    let relative = BTreeMap::from([("PATH".to_owned(), "bin".to_owned())]);
    let error = trusted.find_on("node", &checkout, &relative, false).err().unwrap();
    assert!(error.to_string().contains("relative directories"), "{error}");
}

#[test]
fn on_windows_without_trust_only_the_exe_runs_never_a_batch_file() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (planted, machine) = (base.join("planted"), base.join("machine"));
    program(&planted, "node.cmd");
    let exe = program(&machine, "node.exe");
    // Where it runs, which is never searched, is elsewhere.
    let work = base.join("work");
    fs::create_dir_all(&work).unwrap();
    let untrusted = lookup(false, &[]);
    let found = untrusted.find_on("node", &work, &path(&[&planted, &machine]), true).unwrap();
    assert_eq!(found.program, exe);
    assert!(untrusted.find_on("node", &work, &path(&[&planted]), true).is_err());
    // Nor one named as any other kind of file, though it is there: only the `.exe`.
    program(&machine, "node.com");
    for named in ["node.cmd", "node.com", "node.bat"] {
        assert!(
            untrusted.find_on(named, &work, &path(&[&planted, &machine]), true).is_err(),
            "{named}"
        );
    }
    assert_eq!(untrusted.find_on("node.exe", &work, &path(&[&machine]), true).unwrap().program, exe);
}

#[test]
fn on_windows_under_trust_a_batch_file_runs_as_the_runner_starts_one() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let npm = program(&base.join("node"), "npm.cmd");
    // Spelled as Windows spells it, with a relative entry first.
    let joined = std::env::join_paths([Path::new("relative"), &base.join("node")]).unwrap();
    let environment = BTreeMap::from([("Path".to_owned(), joined.to_string_lossy().into_owned())]);
    let found = lookup(true, &[]).find_on("npm", &base, &environment, true).unwrap();
    assert_eq!(found.program, npm);
    let kept = base.join("node").to_string_lossy().into_owned();
    assert_eq!(
        found.environment,
        [
            ("NoDefaultCurrentDirectoryInExePath".to_owned(), "1".to_owned()),
            ("PATH".to_owned(), kept),
        ]
    );
}

#[cfg(unix)]
#[test]
fn an_untrusted_extractors_node_never_runs_from_the_checkout() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let checkout = base.join("checkout");
    checkout_in(&checkout);
    // Ran, it would leave a mark.
    let marker = base.join("ran");
    let node = checkout.join("bin").join("node");
    fs::create_dir_all(node.parent().unwrap()).unwrap();
    fs::write(&node, format!("#!/bin/sh\ntouch '{}'\n", marker.display())).unwrap();
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&node, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let request = serde_json::json!({
        "protocolVersion": 0,
        "projection": {"id": "test", "definition": {"id": "test", "extractor": "test"}},
        "repository": {
            "root": checkout,
            "checkout": checkout,
            "revision": {"kind": "working-tree", "ref": "working-tree", "commit": "0".repeat(40), "dirty": false}
        },
        "capabilities": {"trusted": false, "network": false}
    });
    let cx = crate::Context::new("test", request)
        .unwrap()
        .with_environment(path(&[&checkout.join("bin")]));
    let error = cx.tool("node").skip_trust_check().run().err().unwrap();
    assert!(format!("{error:#}").contains("without --trust"), "{error:#}");
    assert!(!marker.exists(), "the checkout's node ran");
}

#[test]
fn on_windows_the_batch_files_path_replaces_every_spelling_the_tool_had() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    program(&base.join("node"), "npm.cmd");
    let joined = std::env::join_paths([Path::new("relative"), &base.join("node")]).unwrap();
    let environment = BTreeMap::from([("Path".to_owned(), joined.to_string_lossy().into_owned())]);
    let found = lookup(true, &[]).find_on("npm", &base, &environment, true).unwrap();
    let merged = crate::process::with_overrides(&environment, found.environment.clone(), true);
    // One spelling, which the child sees: the absolute directory alone.
    let kept = base.join("node").to_string_lossy().into_owned();
    assert_eq!(
        merged,
        BTreeMap::from([
            ("NoDefaultCurrentDirectoryInExePath".to_owned(), "1".to_owned()),
            ("PATH".to_owned(), kept.clone()),
        ])
    );
    assert_eq!(path_of(&merged, true).unwrap(), kept.as_str());
    // Elsewhere `Path` is another variable, which stays.
    let merged = crate::process::with_overrides(&environment, found.environment, false);
    assert_eq!(merged["Path"], joined.to_string_lossy());
}

#[cfg(unix)]
#[test]
fn a_tool_without_a_path_is_found_on_the_runners_and_an_empty_path_searches_nothing() {
    let scratch = tempfile::tempdir().unwrap();
    let base = crate::canonical(scratch.path()).unwrap();
    let (checkout, machine) = (base.join("checkout"), base.join("machine"));
    checkout_in(&checkout);
    program(&checkout.join("bin"), "sh");
    let installed = program(&machine, "sh");
    let fallback = std::env::join_paths([checkout.join("bin"), machine.clone()]).unwrap();
    let none = BTreeMap::new();
    // No `PATH` at all: the runner's, by the same rules, so without trust never the checkout's.
    let untrusted = lookup(false, &[&checkout]);
    let found = untrusted.find_with("sh", &checkout, &none, Some(&fallback), false).unwrap();
    assert_eq!(found.program, installed);
    // An empty `PATH` is no reason to look elsewhere, nor is an empty entry the directory it runs in.
    let empty = BTreeMap::from([("PATH".to_owned(), String::new())]);
    program(&checkout, "sh");
    for trusted in [false, true] {
        let error = lookup(trusted, &[&checkout])
            .find_with("sh", &checkout, &empty, Some(&fallback), false)
            .err()
            .unwrap();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    }
    let separators = BTreeMap::from([("PATH".to_owned(), "::".to_owned())]);
    assert!(
        lookup(true, &[])
            .find_with("sh", &checkout, &separators, Some(&fallback), false)
            .is_err()
    );
}

#[test]
fn on_windows_without_trust_a_named_tool_is_an_exe_in_any_case() {
    assert_eq!(untrusted_name("node", true).as_deref(), Some("node.exe"));
    for named in ["NODE.EXE", "node.Exe"] {
        assert_eq!(untrusted_name(named, true).as_deref(), Some(named));
    }
    for refused in ["NODE.COM", "node.Cmd", "tool.bat"] {
        assert_eq!(untrusted_name(refused, true), None, "{refused}");
    }
    assert_eq!(untrusted_name("node.com", false).as_deref(), Some("node.com"));
}

#[test]
fn on_windows_without_trust_a_name_with_a_drive_or_a_stream_never_runs() {
    let untrusted = lookup(false, &[]);
    for named in ["node.exe::$DATA", "C:node"] {
        let error = untrusted.find_on(named, Path::new("."), &BTreeMap::new(), true).err().unwrap();
        assert_eq!(error.kind(), std::io::ErrorKind::NotFound, "{named}");
    }
    // Under trust, and elsewhere, it is as written.
    assert_eq!(
        lookup(true, &[])
            .find_on("C:node", Path::new("."), &BTreeMap::new(), true)
            .unwrap()
            .program,
        Path::new("C:node")
    );
    assert!(untrusted.find_on("C:node", Path::new("."), &BTreeMap::new(), false).is_err());
}

#[cfg(windows)]
#[test]
fn on_windows_without_trust_a_path_with_a_drive_but_no_root_is_refused() {
    let named = r"C:dir\tool.exe";
    let error = lookup(false, &[])
        .find_on(named, Path::new("."), &BTreeMap::new(), true)
        .err()
        .unwrap();
    assert_eq!(error.kind(), std::io::ErrorKind::NotFound);
    assert!(error.to_string().contains("names a drive without its root"), "{error}");
    assert!(error.to_string().contains("name it by its full path"), "{error}");
    // Under trust, it is as written.
    let found = lookup(true, &[]).find_on(named, Path::new("."), &BTreeMap::new(), true).unwrap();
    assert_eq!(found.program, Path::new(named));
}
