use super::*;
use projections_extractor_sdk::{Output, Summaries, testing};
use std::collections::BTreeMap;
use std::fs;
use std::sync::{Arc, Mutex};

/// A built-in whose program, `cmd/echo/main.py`, the tests write.
const ECHO: Program = Program {
    id: "echo",
    libraries: &["library"],
    schema: "graph/v0",
    validate: |_| Ok(()),
};

/// The Python SDK's `projections` module in this checkout.
fn sdk() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../../cli/python").join("projections")
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_name() == "__pycache__" {
            continue;
        }
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

/// An installed distribution's helper directory, with the SDK and `program` as the echo built-in's program, and a
/// repository with one file beside it.
struct Installed {
    scratch: tempfile::TempDir,
}

impl Installed {
    fn new(program: &str) -> Self {
        let scratch = tempfile::tempdir().unwrap();
        let helpers = scratch.path().join("collectors");
        copy(&sdk(), &helpers.join(SDK_ASSET).join("projections"));
        let extractors = helpers.join(EXTRACTORS_ASSET);
        fs::create_dir_all(extractors.join("cmd/echo")).unwrap();
        fs::write(extractors.join("cmd/echo/main.py"), program).unwrap();
        fs::create_dir_all(extractors.join("library/echoed")).unwrap();
        fs::write(extractors.join("library/echoed/__init__.py"), "SAID = 'echoed'\n").unwrap();
        fs::create_dir_all(scratch.path().join("repository")).unwrap();
        fs::write(scratch.path().join("repository/notes.txt"), "notes\n").unwrap();
        Installed { scratch }
    }

    fn helpers(&self) -> PathBuf {
        self.scratch.path().join("collectors")
    }

    /// A context examining the repository, with this process's `PATH` and the files it lists.
    fn context(&self, files: Vec<String>) -> Context {
        let root = self.scratch.path().join("repository").canonicalize().unwrap();
        let definition = json!({"id": "echo", "extractor": "echo"});
        let helpers = self.helpers();
        Context::new("echo", testing::request(&root, definition, false))
            .unwrap()
            .with_environment(BTreeMap::from([("PATH".to_owned(), std::env::var("PATH").unwrap_or_default())]))
            .with_files(files)
            .with_helpers(move || Ok(Some(helpers.clone())))
    }
}

/// Whether this machine has a Python new enough to run a program, as the built-ins need. Without one, the test skips,
/// or fails where `PROJECTIONS_REQUIRE_TOOLCHAINS` names `python` ([`testing::skip_without`]).
fn python_here() -> bool {
    let installed = Installed::new("");
    let cx = installed.context(vec![]);
    let environment = cx.environment(&[]);
    let path = environment.get("PATH").cloned();
    match machine_python(&cx, "echo", installed.scratch.path(), path.as_deref(), &environment) {
        Ok(_) => true,
        Err(error) => {
            testing::skip_without("python", &format!("{error:#}"));
            false
        }
    }
}

#[test]
fn a_program_runs_with_the_machines_python_the_sdk_and_its_libraries() {
    if !python_here() {
        return;
    }
    let installed = Installed::new(
        r#"
import sys
from echoed import SAID
from projections import request, result, warn

warn("Something about the revision")
result(
    [{"id": "file:" + name, "kind": "file", "label": name} for name in request.files()],
    metadata={"said": SAID, "ratio": 0.1, "small": 1e-07, "first": sys.path[0].replace("\\", "/").split("/")[-1]},
)
"#,
    );
    // The program lists the files the context does, not what's on disk.
    let cx = installed.context(vec!["listed.txt".to_owned()]);
    let extraction = run(&cx, &ECHO).unwrap();
    assert_eq!(extraction["entities"][0]["id"], "file:listed.txt");
    assert_eq!(extraction["entities"].as_array().unwrap().len(), 1);
    // Its libraries import; its own directory, never the repository, is first on its path.
    assert_eq!(extraction["metadata"]["said"], "echoed");
    assert_eq!(extraction["metadata"]["first"], "echo");
    // Its numbers are read again as a Rust built-in writes them.
    assert_eq!(serde_json::to_string(&extraction["metadata"]["ratio"]).unwrap(), "0.1");
    let small = serde_json::to_string(&extraction["metadata"]["small"]).unwrap();
    assert_eq!(small, serde_json::to_string(&json!(1e-7)).unwrap());
    assert_ne!(small, "1e-07", "Python's own text");
    assert!(extraction.get("warnings").is_none());
    assert_eq!(
        cx.warnings().into_iter().map(|warning| warning.message).collect::<Vec<_>>(),
        ["Something about the revision"]
    );
}

#[test]
fn a_program_imports_nothing_the_repository_holds_and_passes_pythonpath_on_as_granted() {
    if !python_here() {
        return;
    }
    let installed = Installed::new(
        r#"
import json
import os
from projections import request, result

result([], metadata={"json": json.__file__, "pythonpath": os.environ.get("PYTHONPATH")})
"#,
    );
    let root = installed.scratch.path().join("repository").canonicalize().unwrap();
    // A module of the repository's that shadows the standard library's, which an empty PYTHONPATH entry (the working
    // directory, the repository's root) would put first.
    fs::write(root.join("json.py"), "open('imported', 'w').close()\n").unwrap();
    let separator = if cfg!(windows) { ";" } else { ":" };
    let granted = format!("{separator}{}", installed.scratch.path().join("elsewhere").display());
    let definition = json!({"id": "echo", "extractor": "echo", "execution": {"environment": ["PYTHONPATH"]}});
    let helpers = installed.helpers();
    let cx = Context::new("echo", testing::request(&root, definition, false))
        .unwrap()
        .with_environment(BTreeMap::from([
            ("PATH".to_owned(), std::env::var("PATH").unwrap_or_default()),
            ("PYTHONPATH".to_owned(), granted.clone()),
        ]))
        .with_files(vec!["json.py".to_owned()])
        .with_helpers(move || Ok(Some(helpers.clone())));
    let extraction = run(&cx, &ECHO).unwrap();
    assert!(!root.join("imported").exists(), "the repository's json.py ran");
    assert!(
        !extraction["metadata"]["json"]
            .as_str()
            .unwrap()
            .starts_with(&*root.to_string_lossy())
    );
    // What the program runs gets the granted PYTHONPATH exactly, with nothing of the bridge's.
    assert_eq!(extraction["metadata"]["pythonpath"], granted);
}

#[test]
fn a_nested_project_the_revision_lacks_still_runs_its_program() {
    if !python_here() {
        return;
    }
    let installed = Installed::new("from projections import result\n\nresult([], metadata={'ran': True})\n");
    let root = installed.scratch.path().join("repository").canonicalize().unwrap();
    let mut request = testing::request(&root, json!({"id": "echo", "extractor": "echo"}), false);
    // A revision from before the project was added: its directory isn't on disk.
    request["repository"]["project"] = json!("services/api");
    let helpers = installed.helpers();
    let cx = Context::new("echo", request)
        .unwrap()
        .with_environment(BTreeMap::from([("PATH".to_owned(), std::env::var("PATH").unwrap_or_default())]))
        .with_files(vec![])
        .with_helpers(move || Ok(Some(helpers.clone())));
    assert!(cx.directory().is_none_or(|directory| !directory.is_dir()));
    assert_eq!(run(&cx, &ECHO).unwrap()["metadata"]["ran"], true);
}

#[test]
fn a_programs_failure_report_is_its_failure() {
    if !python_here() {
        return;
    }
    let installed = Installed::new("from projections import fail\n\nfail('The thing failed: fix it', 'The first error')\n");
    let error = run(&installed.context(vec![]), &ECHO).unwrap_err();
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(failed.summary, "The thing failed: fix it");
    assert_eq!(failed.first.unwrap().message, "The first error");

    // A program that ends before it reports anything fails in the bridge's words.
    let installed = Installed::new("import sys\n\nsys.exit(3)\n");
    let error = run(&installed.context(vec![]), &ECHO).unwrap_err();
    assert_eq!(
        Failed::summarized(&error, Summaries::Sdk).summary,
        "The echo program failed: the run's log says why"
    );
}

#[test]
fn a_distribution_without_the_program_says_so() {
    let installed = Installed::new("");
    fs::remove_file(installed.helpers().join(EXTRACTORS_ASSET).join("cmd/echo/main.py")).unwrap();
    let error = run(&installed.context(vec![]), &ECHO).unwrap_err();
    assert_eq!(
        Failed::summarized(&error, Summaries::Sdk).summary,
        "This Projections distribution lacks the Python built-ins' programs: install Projections again"
    );
}

#[test]
fn the_first_python_new_enough_runs_the_program() {
    let installed = Installed::new("");
    let bin = installed.scratch.path().join("bin");
    fs::create_dir_all(&bin).unwrap();
    for name in ["python3", "python"] {
        let file = bin.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        fs::write(&file, "").unwrap();
        // Only a file that may run is found on PATH.
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
        }
    }
    let runs = Arc::new(Mutex::new(Vec::new()));
    let context = |versions: &'static [(&'static str, &'static str)]| {
        let runs = runs.clone();
        installed
            .context(vec![])
            .with_environment(BTreeMap::from([("PATH".to_owned(), bin.to_string_lossy().into_owned())]))
            .with_tools(move |invocation| {
                let program = Path::new(&invocation.argv[0]).file_stem().unwrap().to_string_lossy().into_owned();
                runs.lock().unwrap().push(invocation.argv.to_vec());
                let version = versions
                    .iter()
                    .find(|(name, _)| *name == program)
                    .map_or("", |(_, version)| version);
                if invocation.argv.iter().any(|argument| argument.ends_with("main.py")) {
                    return Ok(Output {
                        stdout: r#"{"protocolVersion":0,"schema":"graph/v0","entities":[],"relationships":[]}"#.to_owned(),
                        stderr: String::new(),
                    });
                }
                Ok(Output {
                    stdout: format!("{version}\n"),
                    stderr: String::new(),
                })
            })
    };
    // `python3` is too old, so `python` runs the program, by its path, with the SDK and the libraries on its path.
    let cx = context(&[("python3", "3.8"), ("python", "3.12")]);
    run(&cx, &ECHO).unwrap();
    let ran = runs.lock().unwrap().clone();
    let last = ran.last().unwrap();
    assert_eq!(Path::new(&last[0]).file_stem().unwrap(), "python");
    assert_eq!(&last[1..4], ISOLATED, "{last:?}");
    assert!(last[4].ends_with(BOOTSTRAP_FILE) && last[5].ends_with("main.py"), "{last:?}");
    assert_eq!(ran.len(), 3, "{ran:?}");

    // Without one new enough, it says what it found.
    let error = run(&context(&[("python3", "3.8"), ("python", "2.7")]), &ECHO).unwrap_err();
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(
        failed.summary,
        "echo needs Python 3.9 or newer on PATH, which runs its program: install Python 3"
    );
    let first = failed.first.unwrap().message;
    assert!(
        first.contains("python3 is Python 3.8; python is Python 2.7; py isn't on PATH"),
        "{first}"
    );
}

#[test]
fn the_machines_program_runs_with_a_path_without_the_repository_or_a_relative_directory() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().join("repository");
    let machine = scratch.path().join("machine");
    fs::create_dir_all(root.join("bin")).unwrap();
    fs::create_dir_all(&machine).unwrap();
    let root = root.canonicalize().unwrap();
    let path = std::env::join_paths([root.join("bin"), PathBuf::from("bin"), machine.clone()]).unwrap();
    let cx = Context::new("echo", testing::request(&root, json!({"id": "echo", "extractor": "echo"}), false))
        .unwrap()
        .with_environment(BTreeMap::from([("PATH".to_owned(), path.to_string_lossy().into_owned())]));
    // What `dotnet` runs by a bare name (its SDK resolver, a muxer it starts) is found on this PATH alone.
    assert_eq!(
        machine_path(&cx).unwrap(),
        ("PATH".to_owned(), machine.to_string_lossy().into_owned())
    );
    // With nothing kept, a search path that searches nothing, never an empty one (the working directory on Unix).
    let cx = cx.with_environment(BTreeMap::from([(
        "PATH".to_owned(),
        root.join("bin").to_string_lossy().into_owned(),
    )]));
    assert_eq!(
        machine_path(&cx).unwrap(),
        ("PATH".to_owned(), projections_extractor_sdk::programs::NO_SEARCH_PATH.to_owned())
    );
}

/// A `git` in `directory` that leaves `marker` behind when it runs, and fails.
#[cfg(unix)]
fn planted_git(directory: &Path, marker: &Path) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(directory).unwrap();
    let git = directory.join("git");
    fs::write(&git, format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display())).unwrap();
    fs::set_permissions(&git, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_commit_read_from_git_objects_never_runs_a_git_the_repository_puts_on_path() {
    if !python_here() {
        return;
    }
    let installed =
        Installed::new("from projections import request, result\n\nresult([], metadata={'notes': request.read_text('notes.txt')})\n");
    let base = installed.scratch.path().canonicalize().unwrap();
    let checkout = base.join("checkout");
    fs::create_dir_all(&checkout).unwrap();
    fs::write(checkout.join("notes.txt"), "committed\n").unwrap();
    // The definition grants PROJECTIONS_GIT, which names the planted Git: the bridge's own value wins.
    let definition = json!({"id": "echo", "extractor": "echo", "execution": {"environment": ["PROJECTIONS_GIT"]}});
    let request = testing::git_objects(&checkout, definition, false);
    let marker = base.join("planted-git-ran");
    // One in the checkout's `bin`, and one through a relative directory, found from where the program runs: the run's
    // own directory, beside this test's in the temporary directory.
    planted_git(&checkout.join("bin"), &marker);
    planted_git(&base.join("relative"), &marker);
    let relative = Path::new("..").join(installed.scratch.path().file_name().unwrap()).join("relative");
    let machine = std::env::var_os("PATH").unwrap_or_default();
    for planted in [checkout.join("bin"), relative] {
        let path = std::env::join_paths(std::iter::once(planted.clone()).chain(std::env::split_paths(&machine))).unwrap();
        let helpers = installed.helpers();
        let cx = Context::new("echo", request.clone())
            .unwrap()
            .with_environment(BTreeMap::from([
                ("PATH".to_owned(), path.to_string_lossy().into_owned()),
                (
                    "PROJECTIONS_GIT".to_owned(),
                    checkout.join("bin").join("git").to_string_lossy().into_owned(),
                ),
            ]))
            .with_helpers(move || Ok(Some(helpers.clone())));
        // The machine's Git reads the commit.
        let extraction = run(&cx, &ECHO).unwrap();
        assert_eq!(extraction["metadata"]["notes"], "committed\n", "{}", planted.display());
        assert!(!marker.exists(), "the git on {} ran", planted.display());
    }
}

/// A script at `file` that may run, holding `body` after its `#!/bin/sh` line.
#[cfg(unix)]
fn script(file: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_version_managers_shim_finds_its_own_tools_never_the_repositorys() {
    if !python_here() {
        return;
    }
    let installed = Installed::new("from projections import result\n\nresult([], metadata={'ran': True})\n");
    let root = installed.scratch.path().join("repository").canonicalize().unwrap();
    let base = installed.scratch.path().canonicalize().unwrap();
    let machine = std::env::var_os("PATH").unwrap_or_default();
    let real = std::env::split_paths(&machine)
        .map(|directory| directory.join("python3"))
        .find(|file| file.is_file())
        .unwrap();
    // A shim `python3`, as a version manager installs, that runs its tool by name; the machine's tool runs Python.
    let shims = base.join("shims");
    script(&shims.join("python3"), "exec projections-version-manager \"$@\"");
    script(
        &shims.join("projections-version-manager"),
        &format!("exec '{}' \"$@\"", real.display()),
    );
    // The repository's tool of that name, first on PATH, which must never run, for the probe or the program.
    let marker = base.join("planted-tool-ran");
    script(
        &root.join("bin").join("projections-version-manager"),
        &format!("touch '{}'\nexit 1", marker.display()),
    );
    let path = std::env::join_paths([root.join("bin"), shims]).unwrap();
    let helpers = installed.helpers();
    let cx = Context::new("echo", testing::request(&root, json!({"id": "echo", "extractor": "echo"}), false))
        .unwrap()
        .with_environment(BTreeMap::from([("PATH".to_owned(), path.to_string_lossy().into_owned())]))
        .with_files(vec![])
        .with_helpers(move || Ok(Some(helpers.clone())));
    assert_eq!(run(&cx, &ECHO).unwrap()["metadata"]["ran"], true);
    assert!(!marker.exists(), "the repository's tool ran");
}

// Python is asked its version, and runs the program, in the run's own directory, never the project's: a shim that logs
// where it starts sees neither the repository nor its project.
#[cfg(unix)]
#[test]
fn python_and_its_version_probe_run_in_the_runs_own_directory() {
    if !python_here() {
        return;
    }
    let installed = Installed::new("from projections import result\n\nresult([], metadata={'ran': True})\n");
    let root = installed.scratch.path().join("repository").canonicalize().unwrap();
    let base = installed.scratch.path().canonicalize().unwrap();
    let machine = std::env::var_os("PATH").unwrap_or_default();
    let real = std::env::split_paths(&machine)
        .map(|directory| directory.join("python3"))
        .find(|file| file.is_file())
        .unwrap();
    let log = base.join("started-in");
    script(
        &base.join("shims/python3"),
        &format!("pwd -P >> '{}'\nexec '{}' \"$@\"", log.display(), real.display()),
    );
    let path = std::env::join_paths([base.join("shims")]).unwrap();
    let helpers = installed.helpers();
    let cx = Context::new("echo", testing::request(&root, json!({"id": "echo", "extractor": "echo"}), false))
        .unwrap()
        .with_environment(BTreeMap::from([("PATH".to_owned(), path.to_string_lossy().into_owned())]))
        .with_files(vec![])
        .with_helpers(move || Ok(Some(helpers.clone())));
    assert_eq!(run(&cx, &ECHO).unwrap()["metadata"]["ran"], true);
    let started = fs::read_to_string(&log).unwrap();
    let directories: Vec<&str> = started.lines().collect();
    // The probe, then the program, from the same directory: the run's own, outside the repository.
    assert_eq!(directories.len(), 2, "{started}");
    assert_eq!(directories[0], directories[1]);
    assert!(!Path::new(directories[0]).starts_with(&root), "{started}");
}

/// A directory whose only program is the interpreter `file`, for a `PATH` holding no `git`: its own when it holds none,
/// else, off Windows, a new one in `scratch` with a link to it; `None` when there is neither.
fn interpreter_alone(file: &Path, scratch: &Path) -> Option<PathBuf> {
    let directory = file.parent()?;
    if !["git", "git.exe"].iter().any(|git| directory.join(git).exists()) {
        return Some(directory.to_path_buf());
    }
    #[cfg(unix)]
    {
        let alone = scratch.join("interpreter");
        fs::create_dir_all(&alone).unwrap();
        std::os::unix::fs::symlink(file, alone.join(file.file_name()?)).unwrap();
        Some(alone)
    }
    #[cfg(not(unix))]
    {
        let _ = scratch;
        None
    }
}

#[test]
fn with_no_git_found_the_program_is_told_so_and_refuses_one_by_name() {
    if !python_here() {
        return;
    }
    let installed = Installed::new(
        r#"
import os
from projections import result
from projections._objects import _git_program

try:
    _git_program()
    refused = None
except RuntimeError as error:
    refused = str(error)
result([], metadata={"signal": os.environ.get("PROJECTIONS_GIT"), "refused": refused})
"#,
    );
    let cx = installed.context(vec![]);
    let environment = cx.environment(&[]);
    let path = environment.get("PATH").cloned();
    let (python, _) = machine_python(&cx, "echo", installed.scratch.path(), path.as_deref(), &environment).unwrap();
    let Some(alone) = interpreter_alone(&python, installed.scratch.path()) else {
        eprintln!("skipped: {} sits beside a git", python.display());
        return;
    };
    // A PATH whose only Git is none: the bridge tells the program so, and the SDK never runs one by name.
    let mut environment = testing::tool_environment();
    environment.insert("PATH".to_owned(), alone.to_string_lossy().into_owned());
    let cx = installed.context(vec![]).with_environment(environment);
    let extraction = run(&cx, &ECHO).unwrap();
    assert_eq!(extraction["metadata"]["signal"], programs::NO_GIT);
    assert_eq!(
        extraction["metadata"]["refused"],
        "git is needed on PATH, outside the repository: install Git"
    );
}

#[test]
fn python_is_found_in_paths_own_order_and_probed_with_gits_directory_first() {
    let installed = Installed::new("");
    let (good, legacy) = (installed.scratch.path().join("good"), installed.scratch.path().join("legacy"));
    // `legacy` holds the machine's Git and an older Python, after `good`'s Python on PATH.
    for (directory, names) in [(&good, &["python3"][..]), (&legacy, &["python3", "git"][..])] {
        fs::create_dir_all(directory).unwrap();
        for name in names {
            let file = directory.join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
            fs::write(&file, "").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
    }
    let path = std::env::join_paths([&good, &legacy]).unwrap().into_string().unwrap();
    let runs = Arc::new(Mutex::new(Vec::new()));
    let recorded = runs.clone();
    let cx = installed
        .context(vec![])
        .with_environment(BTreeMap::from([("PATH".to_owned(), path)]))
        .with_tools(move |invocation| {
            let path = invocation.environment.get("PATH").cloned().unwrap_or_default();
            recorded.lock().unwrap().push((invocation.argv[0].clone(), path));
            let stdout = if invocation.argv.iter().any(|argument| argument.ends_with("main.py")) {
                r#"{"protocolVersion":0,"schema":"graph/v0","entities":[],"relationships":[]}"#.to_owned()
            } else if invocation.argv[0].contains("legacy") {
                "3.8\n".to_owned()
            } else {
                "3.12\n".to_owned()
            };
            Ok(Output {
                stdout,
                stderr: String::new(),
            })
        });
    run(&cx, &ECHO).unwrap();
    let ran = runs.lock().unwrap().clone();
    // `good`'s Python is probed and runs the program, never `legacy`'s, though Git's directory comes first on the
    // PATH both run with.
    assert!(ran.iter().all(|(program, _)| program.contains("good")), "{ran:?}");
    let confined = std::env::join_paths([&legacy, &good]).unwrap().into_string().unwrap();
    assert!(ran.iter().all(|(_, path)| *path == confined), "{ran:?}");
}

#[cfg(unix)]
#[test]
fn a_shim_that_runs_a_versioned_interpreter_by_name_finds_it_after_gits_directory() {
    if !python_here() {
        return;
    }
    let installed = Installed::new("from projections import result\n\nresult([], metadata={'ran': True})\n");
    let root = installed.scratch.path().join("repository").canonicalize().unwrap();
    let base = installed.scratch.path().canonicalize().unwrap();
    let machine = std::env::var_os("PATH").unwrap_or_default();
    let real = std::env::split_paths(&machine)
        .map(|directory| directory.join("python3"))
        .find(|file| file.is_file())
        .unwrap();
    // A shim `python3` that runs a versioned interpreter by name, which sits in a directory of its own after it on
    // PATH, and Git's directory last, which the confined PATH puts first.
    let (shims, versions, git) = (base.join("shims"), base.join("versions"), base.join("git"));
    script(&shims.join("python3"), "exec projections-python3.9 \"$@\"");
    // The versioned interpreter, which hands over to the machine's (a link wouldn't do: macOS's `python3` runs by name).
    script(
        &versions.join("projections-python3.9"),
        &format!("exec '{}' \"$@\"", real.display()),
    );
    script(&git.join("git"), "exit 1");
    let path = std::env::join_paths([shims, versions, git]).unwrap();
    let helpers = installed.helpers();
    let cx = Context::new("echo", testing::request(&root, json!({"id": "echo", "extractor": "echo"}), false))
        .unwrap()
        .with_environment(BTreeMap::from([("PATH".to_owned(), path.to_string_lossy().into_owned())]))
        .with_files(vec![])
        .with_helpers(move || Ok(Some(helpers.clone())));
    assert_eq!(run(&cx, &ECHO).unwrap()["metadata"]["ran"], true);
}

#[test]
fn an_interpreter_in_a_checkout_the_request_doesnt_name_is_passed_over_from_inside_it() {
    let scratch = tempfile::tempdir().unwrap();
    // Without Windows' `\\?\` prefix, which Git refuses.
    let base = projections_extractor_sdk::canonical(scratch.path()).unwrap();
    let (checkout, metadata, machine) = (base.join("checkout"), base.join("metadata"), base.join("machine"));
    fs::create_dir_all(&checkout).unwrap();
    fs::write(checkout.join("notes.txt"), "notes\n").unwrap();
    let git = |args: &[&std::ffi::OsStr]| {
        let output = std::process::Command::new("git")
            .args(args)
            .current_dir(&checkout)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    // `git init --separate-git-dir`, with no `core.worktree` naming the checkout: the request names only `metadata`.
    git(&["init".as_ref(), "-q".as_ref(), "--separate-git-dir".as_ref(), metadata.as_os_str()]);
    git(&["add".as_ref(), "-A".as_ref()]);
    let tree = git(&["write-tree".as_ref()]);
    let request = json!({
        "protocolVersion": 0,
        "projection": {"id": "echo", "definition": {"id": "echo", "extractor": "echo"}},
        "repository": {
            "mode": "git-objects",
            "git": {"directory": metadata, "tree": tree},
            "revision": {"kind": "commit", "ref": "HEAD", "commit": tree, "dirty": false}
        },
        "capabilities": {"trusted": false, "network": false}
    });
    let cx = Context::new("echo", request).unwrap();
    // Python and PHP in the checkout's `bin` (a virtual environment's, say), ahead of the machine's on PATH.
    for interpreter in ["python3", "php"] {
        for directory in [checkout.join("bin"), machine.clone()] {
            fs::create_dir_all(&directory).unwrap();
            let file = directory.join(format!("{interpreter}{}", std::env::consts::EXE_SUFFIX));
            fs::write(&file, "").unwrap();
            #[cfg(unix)]
            {
                use std::os::unix::fs::PermissionsExt;
                fs::set_permissions(&file, fs::Permissions::from_mode(0o755)).unwrap();
            }
        }
    }
    let path = std::env::join_paths([checkout.join("bin"), machine.clone()])
        .unwrap()
        .into_string()
        .unwrap();
    // From inside the checkout, as the runner starts an extractor, both are passed over for the machine's.
    let inside = projections_extractor_sdk::programs::repository_directories_from(&cx, Some(&checkout));
    for interpreter in ["python3", "php"] {
        let found = resolve(interpreter, Some(&path), &inside).unwrap();
        assert_eq!(found.parent(), Some(machine.as_path()), "{interpreter}");
    }
    // Run from elsewhere, nothing under the Git directory names the checkout, but its own `.git` leads to the
    // repository's, so it's kept out from anywhere.
    let elsewhere = projections_extractor_sdk::programs::repository_directories_from(&cx, Some(&machine));
    let found = resolve("python3", Some(&path), &elsewhere).unwrap();
    assert_eq!(found.parent(), Some(machine.as_path()));
}
