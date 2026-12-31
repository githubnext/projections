use super::*;
use projections_extractor_sdk::{Summaries, testing};
use std::collections::BTreeMap;
use std::fs;

/// A built-in whose program, `cmd/echo/main.rb`, the tests write.
const ECHO: Program = Program {
    id: "echo",
    libraries: &["library/lib"],
    schema: "graph/v0",
    validate: |_| Ok(()),
};

/// A fresh directory in the system's temporary directory, canonical, without Windows' `\\?\` verbatim prefix, which Git
/// can't take as a `--git-dir`, as the runner never gives one. Never in this checkout, which the bridge keeps programs
/// out of as the one the process runs in ([`programs::repository_directories`]).
pub(crate) fn scratch(name: &str) -> PathBuf {
    let root = std::env::temp_dir()
        .join("projections-ruby-support-tests")
        .join(format!("{}-{name}", std::process::id()));
    let _ = fs::remove_dir_all(&root);
    fs::create_dir_all(&root).unwrap();
    projections_extractor_sdk::canonical(&root).unwrap()
}

/// The names below the root of `path`.
fn below_root(path: &Path) -> Vec<&std::ffi::OsStr> {
    path.components()
        .filter_map(|component| match component {
            std::path::Component::Normal(name) => Some(name),
            _ => None,
        })
        .collect()
}

/// `target`, an absolute path, as a relative one from this process's directory: up to its root, then down.
fn from_here(target: &Path) -> PathBuf {
    let here = std::env::current_dir().unwrap();
    let mut relative: PathBuf = std::iter::repeat_n("..", below_root(&here).len()).collect();
    relative.extend(below_root(target));
    relative
}

fn copy(from: &Path, to: &Path) {
    fs::create_dir_all(to).unwrap();
    for entry in fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        if entry.file_type().unwrap().is_dir() {
            copy(&entry.path(), &to.join(entry.file_name()));
        } else {
            fs::copy(entry.path(), to.join(entry.file_name())).unwrap();
        }
    }
}

/// An installed distribution's helper directory, with the Ruby SDK and `program` as the echo built-in's program, and a
/// repository with one file beside it.
struct Installed {
    root: PathBuf,
}

impl Installed {
    fn new(name: &str, program: &str) -> Self {
        let root = scratch(name);
        let helpers = root.join("collectors");
        copy(
            &Path::new(env!("CARGO_MANIFEST_DIR")).join("../sdk-ruby/lib"),
            &helpers.join(SDK_ASSET),
        );
        let extractors = helpers.join(EXTRACTORS_ASSET);
        fs::create_dir_all(extractors.join("cmd/echo")).unwrap();
        fs::write(extractors.join("cmd/echo/main.rb"), program).unwrap();
        fs::create_dir_all(extractors.join("library/lib")).unwrap();
        fs::write(extractors.join("library/lib/echoed.rb"), "ECHOED = \"echoed\"\n").unwrap();
        fs::create_dir_all(root.join("repository")).unwrap();
        fs::write(root.join("repository/notes.txt"), "notes\n").unwrap();
        Installed { root }
    }

    /// A context examining the repository, with `environment` beside this process's `PATH`, and the files it lists.
    fn context(&self, files: Vec<String>, definition: Value, environment: &[(&str, &str)]) -> Context {
        let root = self.root.join("repository");
        let helpers = self.root.join("collectors");
        let mut variables = BTreeMap::from([("PATH".to_owned(), std::env::var("PATH").unwrap_or_default())]);
        variables.extend(environment.iter().map(|(name, value)| ((*name).to_owned(), (*value).to_owned())));
        Context::new("echo", testing::request(&root, definition, false))
            .unwrap()
            .with_environment(variables)
            .with_files(files)
            .with_helpers(move || Ok(Some(helpers.clone())))
    }
}

fn echo() -> Value {
    json!({"id": "echo", "extractor": "echo"})
}

/// The Ruby `run` would run the program with, for `cx`, asked its version in `directory`.
fn found_ruby(cx: &Context, directory: &Path) -> Result<PathBuf> {
    let (environment, search) = confined(cx)?;
    machine_ruby(cx, "echo", directory, search.as_deref(), &environment)
}

/// Whether this machine has a Ruby new enough to run a program, as the built-ins need: probed once, as the tests that
/// ask run at once and would otherwise each replace the probe's directory while another reads it.
fn ruby_here() -> bool {
    static HERE: std::sync::OnceLock<bool> = std::sync::OnceLock::new();
    *HERE.get_or_init(|| {
        let installed = Installed::new("probe", "");
        let ruby = found_ruby(&installed.context(vec![], echo(), &[]), &installed.root);
        if ruby.is_err() {
            eprintln!(
                "no Ruby {}.{} or newer is on PATH, so a program isn't run",
                MINIMUM_RUBY.0, MINIMUM_RUBY.1
            );
        }
        ruby.is_ok()
    })
}

#[test]
fn a_ruby_is_ready_when_it_is_outside_the_repository_and_new_enough() {
    let root = scratch("ready");
    let bin = root.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let ruby = bin.join(format!("{LAUNCHER}{}", std::env::consts::EXE_SUFFIX));
    fs::write(&ruby, "").unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(&ruby, fs::Permissions::from_mode(0o755)).unwrap();
    }
    let path = bin.to_string_lossy().into_owned();
    let said = |printed: Option<&str>| ready(Some(&path), &[], |_| printed.map(str::to_owned));
    assert_eq!(said(Some("3.3")).unwrap(), ruby);
    assert_eq!(said(Some("3.4\n")).unwrap(), ruby);
    assert_eq!(said(Some("3.2")).unwrap_err(), "ruby is Ruby 3.2");
    assert_eq!(said(Some("")).unwrap_err(), "ruby didn't say its version");
    assert_eq!(said(None).unwrap_err(), "ruby didn't run");
    // One only inside the repository never runs, nor one off PATH.
    let inside = ready(Some(&path), std::slice::from_ref(&root), |_| Some("3.3".to_owned())).unwrap_err();
    assert!(inside.contains("only inside the repository"), "{inside}");
    assert_eq!(ready(None, &[], |_| Some("3.3".to_owned())).unwrap_err(), "ruby isn't on PATH");
}

#[test]
fn a_program_runs_with_the_machines_ruby_the_sdk_and_its_libraries() {
    if !ruby_here() {
        return;
    }
    let installed = Installed::new(
        "runs",
        r#"require "githubnext/projections"
require "echoed"

GitHubNext::Projections.run do |request|
  request.warn("Something about the revision")
  entities = request.files.map { |name| {"id" => "file:#{name}", "kind" => "file", "label" => name} }
  {"entities" => entities, "relationships" => [],
   "metadata" => {"said" => ECHOED, "ratio" => 0.1, "small" => 1e-07, "first" => $LOAD_PATH.first.split("/").last(2).join("/")}}
end
"#,
    );
    // The program lists the files the context does, not what's on disk.
    let cx = installed.context(vec!["listed.txt".to_owned()], echo(), &[]);
    let extraction = run(&cx, &ECHO).unwrap();
    assert_eq!(extraction["entities"][0]["id"], "file:listed.txt");
    assert_eq!(extraction["entities"].as_array().unwrap().len(), 1);
    // Its libraries load; the SDK's directory, never the repository, is first on its load path.
    assert_eq!(extraction["metadata"]["said"], "echoed");
    assert_eq!(extraction["metadata"]["first"], "helpers/ruby-sdk");
    // Its numbers are read again as a Rust built-in writes them.
    assert_eq!(serde_json::to_string(&extraction["metadata"]["ratio"]).unwrap(), "0.1");
    assert_eq!(
        serde_json::to_string(&extraction["metadata"]["small"]).unwrap(),
        serde_json::to_string(&json!(1e-7)).unwrap()
    );
    assert!(extraction.get("warnings").is_none());
    assert_eq!(
        cx.warnings().into_iter().map(|warning| warning.message).collect::<Vec<_>>(),
        ["Something about the revision"]
    );
}

/// Runs `git` in `directory` with no system or global configuration, answering what it prints.
fn git(directory: &Path, arguments: &[&str]) -> String {
    let output = std::process::Command::new("git")
        .args(["-c", "user.name=t", "-c", "user.email=t@example.com"])
        .args(arguments)
        .current_dir(directory)
        .env("GIT_CONFIG_NOSYSTEM", "1")
        .env("GIT_CONFIG_GLOBAL", if cfg!(windows) { "NUL" } else { "/dev/null" })
        .output()
        .unwrap();
    assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
    String::from_utf8(output.stdout).unwrap().trim().to_owned()
}

#[test]
fn a_commits_git_objects_are_listed_once_by_the_program() {
    if !ruby_here() {
        return;
    }
    let installed = Installed::new(
        "objects",
        r#"require "githubnext/projections"

GitHubNext::Projections.run do |request|
  entities = request.files.map { |name| {"id" => "file:#{name}", "kind" => "file", "label" => request.read_text(name)} }
  git = %w[GIT_EXEC_PATH GIT_TEMPLATE_DIR].to_h { |name| [name, ENV[name]] }
  {"entities" => entities, "relationships" => [], "metadata" => {"listing" => request.repository.key?("files"), "git" => git}}
end
"#,
    );
    let repository = installed.root.join("repository");
    git(&repository, &["init", "-q"]);
    git(&repository, &["add", "-A"]);
    git(&repository, &["commit", "-qm", "one"]);
    let tree = git(&repository, &["rev-parse", "HEAD^{tree}"]);
    // The working tree isn't the commit: the program reads the tree.
    fs::write(repository.join("notes.txt"), "changed\n").unwrap();
    fs::write(repository.join("untracked.txt"), "untracked\n").unwrap();
    let mut request = testing::request(&repository, echo(), false);
    request["repository"] = json!({
        "mode": "git-objects",
        "git": {"directory": repository.join(".git"), "tree": tree},
        "revision": {"kind": "commit", "ref": "0".repeat(40), "commit": "0".repeat(40), "dirty": false}
    });
    let helpers = installed.root.join("collectors");
    // PATH, and on Windows the system's locations Git needs there, as the runner gives every extractor; and, as it
    // gives a built-in that reads Git objects, where Git's own programs and templates are.
    let mut path: BTreeMap<String, String> = ["PATH", "SystemRoot", "windir", "ComSpec", "PATHEXT"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok().map(|value| (name.to_owned(), value)))
        .collect();
    let exec_path = git(&repository, &["--exec-path"]);
    let templates = installed.root.join("templates");
    fs::create_dir_all(&templates).unwrap();
    path.insert("GIT_EXEC_PATH".to_owned(), exec_path.clone());
    path.insert("GIT_TEMPLATE_DIR".to_owned(), templates.to_string_lossy().into_owned());
    let given = {
        let helpers = helpers.clone();
        Context::new("echo", request.clone())
            .unwrap()
            .with_environment(path.clone())
            .with_helpers(move || Ok(Some(helpers.clone())))
            .with_files(vec![])
    };
    let cx = Context::new("echo", request)
        .unwrap()
        .with_environment(path)
        .with_helpers(move || Ok(Some(helpers.clone())));
    // Files a caller gives the context are the program's, though it reads Git objects: none here.
    let extraction = run(&given, &ECHO).unwrap();
    assert_eq!(extraction["metadata"]["listing"], true);
    assert_eq!(extraction["entities"], json!([]));
    let extraction = run(&cx, &ECHO).unwrap();
    assert_eq!(extraction["entities"].as_array().unwrap().len(), 1);
    assert_eq!(extraction["entities"][0]["id"], "file:notes.txt");
    assert_eq!(extraction["entities"][0]["label"], "notes\n");
    // The bridge hands the program no listing of its own: the program lists the tree, which the bridge never did.
    assert_eq!(extraction["metadata"]["listing"], false);
    // It hands it where Git's own programs and templates are, with which the program runs Git.
    assert_eq!(extraction["metadata"]["git"]["GIT_EXEC_PATH"], exec_path);
    assert_eq!(
        extraction["metadata"]["git"]["GIT_TEMPLATE_DIR"],
        templates.to_string_lossy().as_ref()
    );
}

#[test]
fn a_commits_git_objects_are_read_with_a_git_outside_the_repository_never_one_it_holds() {
    if !ruby_here() {
        return;
    }
    let name = "planted-git";
    let installed = Installed::new(
        name,
        r#"require "githubnext/projections"

GitHubNext::Projections.run do |request|
  entities = request.files.map { |name| {"id" => "file:#{name}", "kind" => "file", "label" => request.read_text(name)} }
  {"entities" => entities, "relationships" => []}
end
"#,
    );
    let repository = installed.root.join("repository");
    git(&repository, &["init", "-q"]);
    git(&repository, &["add", "-A"]);
    git(&repository, &["commit", "-qm", "one"]);
    let tree = git(&repository, &["rev-parse", "HEAD^{tree}"]);
    // A `git` the checkout holds, which says so if it ever runs: on Windows as a batch file too, which isn't `git.exe`.
    let marker = installed.root.join("planted-git-ran");
    let bin = repository.join("bin");
    fs::create_dir_all(&bin).unwrap();
    let script = format!("#!/bin/sh\necho ran > '{}'\nexit 1\n", marker.display());
    fs::write(bin.join("git"), &script).unwrap();
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        fs::set_permissions(bin.join("git"), fs::Permissions::from_mode(0o755)).unwrap();
    }
    for batch in ["git.bat", "git.cmd"] {
        fs::write(bin.join(batch), format!("@echo ran > \"{}\"\r\nexit /b 1\r\n", marker.display())).unwrap();
    }
    let mut request = testing::request(&repository, echo(), false);
    request["repository"] = json!({
        "mode": "git-objects",
        "git": {"directory": repository.join(".git"), "tree": tree},
        "revision": {"kind": "commit", "ref": "0".repeat(40), "commit": "0".repeat(40), "dirty": false}
    });
    // The checkout's `bin` first on PATH, absolute and then relative (from this test's directory, the crate's), before
    // the machine's own.
    let relative = from_here(&bin);
    let mut entries = vec![bin.clone(), relative];
    entries.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let path = std::env::join_paths(entries).unwrap().into_string().unwrap();
    let mut environment: BTreeMap<String, String> = ["SystemRoot", "windir", "ComSpec", "PATHEXT"]
        .into_iter()
        .filter_map(|name| std::env::var(name).ok().map(|value| (name.to_owned(), value)))
        .collect();
    environment.insert("PATH".to_owned(), path);
    let helpers = installed.root.join("collectors");
    let cx = Context::new("echo", request)
        .unwrap()
        .with_environment(environment)
        .with_helpers(move || Ok(Some(helpers.clone())));
    let extraction = run(&cx, &ECHO).unwrap();
    // The machine's Git read the commit, and the checkout's never ran.
    assert_eq!(extraction["entities"][0]["id"], "file:notes.txt");
    assert_eq!(extraction["entities"][0]["label"], "notes\n");
    assert!(!marker.exists(), "the checkout's git ran");
}

#[test]
fn a_commits_git_objects_need_a_git_outside_the_repository() {
    if !ruby_here() {
        return;
    }
    let installed = Installed::new("no-git", "");
    let repository = installed.root.join("repository");
    git(&repository, &["init", "-q"]);
    git(&repository, &["add", "-A"]);
    git(&repository, &["commit", "-qm", "one"]);
    let tree = git(&repository, &["rev-parse", "HEAD^{tree}"]);
    let mut request = testing::request(&repository, echo(), false);
    request["repository"] = json!({
        "mode": "git-objects",
        "git": {"directory": repository.join(".git"), "tree": tree},
        "revision": {"kind": "commit", "ref": "0".repeat(40), "commit": "0".repeat(40), "dirty": false}
    });
    let ruby = found_ruby(&installed.context(vec![], echo(), &[]), &installed.root).unwrap();
    // Only Ruby's directory is on PATH, and a `git` the checkout holds.
    let bin = repository.join("bin");
    fs::create_dir_all(&bin).unwrap();
    fs::write(bin.join(format!("git{}", std::env::consts::EXE_SUFFIX)), "").unwrap();
    let path = std::env::join_paths([bin, ruby.parent().unwrap().to_path_buf()])
        .unwrap()
        .into_string()
        .unwrap();
    let cx = Context::new("echo", request)
        .unwrap()
        .with_environment(BTreeMap::from([("PATH".to_owned(), path)]));
    if ruby.with_file_name(format!("git{}", std::env::consts::EXE_SUFFIX)).exists() {
        // Ruby's directory holds a Git of its own (Homebrew's `bin`, say), which is outside the repository.
        return;
    }
    let error = format!("{:#}", confined(&cx).unwrap_err());
    assert!(error.contains("no git on PATH outside the repository"), "{error}");
}

/// Writes an executable shell script, `body`, to `file`.
#[cfg(unix)]
fn script(file: &Path, body: &str) {
    use std::os::unix::fs::PermissionsExt;
    fs::create_dir_all(file.parent().unwrap()).unwrap();
    fs::write(file, format!("#!/bin/sh\n{body}\n")).unwrap();
    fs::set_permissions(file, fs::Permissions::from_mode(0o755)).unwrap();
}

// A version manager's `ruby` is a script that runs its own tool by name (`rbenv`, `asdf`): asked its version and run,
// it finds that tool outside the repository, never one the checkout holds earlier on PATH.
#[cfg(unix)]
#[test]
fn a_version_managers_ruby_finds_its_tools_outside_the_repository_never_ones_it_holds() {
    if !ruby_here() {
        return;
    }
    let installed = Installed::new(
        "shim",
        r#"require "githubnext/projections"

GitHubNext::Projections.run { |request| {"entities" => [], "relationships" => []} }
"#,
    );
    let real = found_ruby(&installed.context(vec![], echo(), &[]), &installed.root).unwrap();
    let marker = installed.root.join("planted-tool-ran");
    let planted = installed.root.join("repository/bin");
    script(
        &planted.join("rubyshim-tool"),
        &format!("echo ran > '{}'\nexit 1", marker.display()),
    );
    let (shims, tools) = (installed.root.join("shims"), installed.root.join("tools"));
    script(&shims.join("ruby"), "exec rubyshim-tool \"$@\"");
    script(&tools.join("rubyshim-tool"), &format!("exec '{}' \"$@\"", real.display()));
    let path = std::env::join_paths([&planted, &shims, &tools]).unwrap().into_string().unwrap();
    let cx = installed.context(vec!["notes.txt".to_owned()], echo(), &[("PATH", &path)]);
    // Asked in a directory of its own, as the bridge asks it, which holds none of the programs it runs.
    let away = installed.root.join("away");
    fs::create_dir_all(&away).unwrap();
    assert_eq!(found_ruby(&cx, &away).unwrap(), shims.join("ruby"));
    run(&cx, &ECHO).unwrap();
    assert!(!marker.exists(), "the checkout's tool ran");
}

// A relative directory on PATH is never searched, though it holds a `git` outside the repository: the absolute
// directory it names is.
#[cfg(unix)]
#[test]
fn a_relative_directory_on_path_is_never_searched_even_outside_the_repository() {
    let name = "relative-git";
    let installed = Installed::new(name, "");
    let tools = installed.root.join("tools");
    script(&tools.join(programs::GIT), "exit 0");
    // From this test's directory, the crate's: `tools` beside the repository, not in it.
    let relative = from_here(&tools);
    assert_eq!(fs::canonicalize(&relative).unwrap(), fs::canonicalize(&tools).unwrap());
    let relative = relative.to_string_lossy().into_owned();
    let cx = installed.context(vec![], echo(), &[]);
    let repositories = interpreter::repositories(&cx);
    let excluded: Vec<&Path> = repositories.iter().map(PathBuf::as_path).collect();
    let git_on = |path: &str| {
        let environment = BTreeMap::from([("PATH".to_owned(), path.to_owned())]);
        let child = programs::child_path(&environment, &[programs::GIT], &excluded, false).unwrap();
        child.found(programs::GIT).map(Path::to_path_buf)
    };
    assert_eq!(git_on(&relative), None);
    assert_eq!(probe_path(Some(&relative), &repositories), programs::NO_SEARCH_PATH);
    let absolute = tools.to_string_lossy().into_owned();
    assert_eq!(git_on(&absolute), Some(tools.join(programs::GIT)));
    assert_eq!(probe_path(Some(&absolute), &repositories), absolute);
}

// Windows spells it `Path`: given both spellings, the program gets one `PATH`, filtered, and no other spelling beside it.
#[test]
fn every_spelling_of_path_gives_way_to_one_filtered_path() {
    let installed = Installed::new("spellings", "");
    let outside = installed.root.join("tools");
    let inside = installed.root.join("repository/bin");
    fs::create_dir_all(&outside).unwrap();
    fs::create_dir_all(&inside).unwrap();
    let both = std::env::join_paths([&inside, &outside]).unwrap().into_string().unwrap();
    let cx = installed.context(vec![], echo(), &[("PATH", &both), ("Path", &inside.to_string_lossy())]);
    let (environment, _) = confined(&cx).unwrap();
    let spellings: Vec<&String> = environment.keys().filter(|name| name.eq_ignore_ascii_case("PATH")).collect();
    assert_eq!(spellings.len(), 1, "{spellings:?}");
    let kept: Vec<PathBuf> = std::env::split_paths(&environment[spellings[0]]).collect();
    // Elsewhere `PATH` is the search path, and `Path` another variable; on Windows the child reads the later spelling.
    if !cfg!(windows) {
        assert!(kept.contains(&outside), "{kept:?}");
    }
    assert!(!kept.contains(&inside), "{kept:?}");
}

// A checkout made with `git init --separate-git-dir`, whose Git-objects request names only its Git directory: run from
// inside it, as the runner starts an extractor, a `ruby` and a `git` in its `bin`, ahead of the machine's on PATH, are
// both passed over for the machine's.
#[test]
fn a_ruby_and_git_in_a_checkout_the_request_doesnt_name_are_passed_over_from_inside_it() {
    let base = scratch("separate");
    let (checkout, metadata, machine) = (base.join("checkout"), base.join("metadata"), base.join("machine"));
    fs::create_dir_all(&checkout).unwrap();
    fs::write(checkout.join("notes.txt"), "notes\n").unwrap();
    git(&checkout, &["init", "-q", "--separate-git-dir", &metadata.to_string_lossy()]);
    git(&checkout, &["add", "-A"]);
    let tree = git(&checkout, &["write-tree"]);
    let request = json!({
        "protocolVersion": 0,
        "projection": {"id": "echo", "definition": echo()},
        "repository": {
            "mode": "git-objects",
            "git": {"directory": metadata, "tree": tree},
            "revision": {"kind": "commit", "ref": "HEAD", "commit": tree, "dirty": false}
        },
        "capabilities": {"trusted": false, "network": false}
    });
    let cx = Context::new("echo", request).unwrap();
    for program in [LAUNCHER, programs::GIT] {
        for directory in [checkout.join("bin"), machine.clone()] {
            fs::create_dir_all(&directory).unwrap();
            let file = directory.join(format!("{program}{}", std::env::consts::EXE_SUFFIX));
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
    let environment = BTreeMap::from([("PATH".to_owned(), path.clone())]);
    let inside = programs::repository_directories_from(&cx, Some(&checkout));
    let excluded: Vec<&Path> = inside.iter().map(PathBuf::as_path).collect();
    let ruby = interpreter::resolve(LAUNCHER, Some(&path), &inside).unwrap();
    assert_eq!(ruby.parent(), Some(machine.as_path()));
    let child = programs::child_path(&environment, &[programs::GIT], &excluded, cfg!(windows)).unwrap();
    assert_eq!(child.found(programs::GIT).and_then(Path::parent), Some(machine.as_path()));
    assert_eq!(
        std::env::split_paths(&child.value).collect::<Vec<_>>(),
        std::slice::from_ref(&machine)
    );
    // Run from elsewhere, nothing under the Git directory names the checkout, but its own `.git` leads to the
    // repository's, so it's kept out from anywhere.
    let elsewhere = programs::repository_directories_from(&cx, Some(&machine));
    let ruby = interpreter::resolve(LAUNCHER, Some(&path), &elsewhere).unwrap();
    assert_eq!(ruby.parent(), Some(machine.as_path()));
}

// The runner starts an extractor in the examined repository's checkout, which a request read from Git objects may not
// name. This test runs in this repository's checkout, the crate's directory, examining another: a `ruby` and a `git`
// planted in this checkout, first on PATH, are passed over because the process runs inside it, as the bridge's
// `repository_directories` adds the checkout of the working directory.
#[cfg(unix)]
#[test]
fn a_ruby_and_git_in_the_checkout_the_process_runs_in_are_passed_over() {
    if !ruby_here() {
        return;
    }
    let planted = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../../target/ruby-support-working-directory")
        .join(std::process::id().to_string())
        .join("bin");
    let _ = fs::remove_dir_all(&planted);
    fs::create_dir_all(&planted).unwrap();
    let planted = fs::canonicalize(&planted).unwrap();
    let marker = planted.join("ran");
    script(&planted.join(LAUNCHER), &format!("echo ran > '{}'\nexit 1", marker.display()));
    script(&planted.join(programs::GIT), &format!("echo ran > '{}'\nexit 1", marker.display()));
    let mut entries = vec![planted.clone()];
    entries.extend(std::env::split_paths(&std::env::var_os("PATH").unwrap_or_default()));
    let path = std::env::join_paths(entries).unwrap().into_string().unwrap();
    // A repository elsewhere: nothing in the request names this checkout.
    let installed = Installed::new("working-directory", "");
    let cx = installed.context(vec![], echo(), &[("PATH", &path)]);
    let (environment, _) = confined(&cx).unwrap();
    let searched: Vec<PathBuf> = std::env::split_paths(&environment["PATH"]).collect();
    assert!(!searched.contains(&planted), "{searched:?}");
    assert!(environment[programs::GIT_VARIABLE] != planted.join(programs::GIT).to_string_lossy());
    let ruby = found_ruby(&cx, &installed.root).unwrap();
    assert_ne!(ruby.parent(), Some(planted.as_path()));
    assert!(!marker.exists(), "a planted program ran");
    let _ = fs::remove_dir_all(planted.parent().unwrap());
}

#[test]
fn a_program_loads_nothing_the_repository_holds_even_when_granted() {
    if !ruby_here() {
        return;
    }
    let installed = Installed::new(
        "isolated",
        r#"require "githubnext/projections"
require "json"

GitHubNext::Projections.run do |_request|
  {"entities" => [], "relationships" => [],
   "metadata" => {"json" => $LOADED_FEATURES.find { |file| file.end_with?("/json.rb") }, "rubylib" => ENV["RUBYLIB"]}}
end
"#,
    );
    let root = installed.root.join("repository");
    // A library of the repository's that shadows the standard library's, which a granted RUBYLIB would put first.
    fs::write(root.join("json.rb"), "File.write(File.join(__dir__, \"loaded\"), \"\")\n").unwrap();
    let definition = json!({"id": "echo", "extractor": "echo", "execution": {"environment": ["RUBYLIB", "RUBYOPT"]}});
    let root_text = root.to_string_lossy().into_owned();
    let requires = format!("-r{root_text}/json");
    let cx = installed.context(
        vec!["json.rb".to_owned()],
        definition,
        &[("RUBYLIB", &root_text), ("RUBYOPT", &requires)],
    );
    let extraction = run(&cx, &ECHO).unwrap();
    assert!(!root.join("loaded").exists(), "the repository's json.rb ran");
    assert!(!extraction["metadata"]["json"].as_str().unwrap().starts_with(&root_text));
    assert_eq!(extraction["metadata"]["rubylib"], Value::Null);
}

#[test]
fn a_programs_failure_report_is_its_failure() {
    if !ruby_here() {
        return;
    }
    let installed = Installed::new(
        "reported",
        "require \"githubnext/projections\"\n\nGitHubNext::Projections.run { GitHubNext::Projections.fail(\"The thing failed: fix it\", \"The first error\") }\n",
    );
    let error = run(&installed.context(vec![], echo(), &[]), &ECHO).unwrap_err();
    let failed = Failed::summarized(&error, Summaries::Sdk);
    assert_eq!(failed.summary, "The thing failed: fix it");
    assert_eq!(failed.first.unwrap().message, "The first error");

    // A program that ends before it reports anything fails in the bridge's words.
    let installed = Installed::new("ended", "exit 3\n");
    let error = run(&installed.context(vec![], echo(), &[]), &ECHO).unwrap_err();
    assert_eq!(
        Failed::summarized(&error, Summaries::Sdk).summary,
        "The echo program failed: the run's log says why"
    );
}

#[test]
fn a_distribution_without_the_program_says_so() {
    let installed = Installed::new("incomplete", "");
    fs::remove_file(installed.root.join("collectors").join(EXTRACTORS_ASSET).join("cmd/echo/main.rb")).unwrap();
    let error = run(&installed.context(vec![], echo(), &[]), &ECHO).unwrap_err();
    assert_eq!(
        Failed::summarized(&error, Summaries::Sdk).summary,
        "This Projections distribution lacks the Ruby built-ins' programs: install Projections again"
    );
}

#[test]
fn an_extraction_is_read_past_serde_jsons_recursion_limit_within_its_own() {
    let nested = |depth: usize| format!("{}{}", "[".repeat(depth), "]".repeat(depth));
    let deep = format!(r#"{{"entities": [{{"data": {{"default": {}, "text": "[[{{\"]"}}}}]}}"#, nested(127));
    assert_eq!(nesting(&deep), 131);
    assert!(written(&deep).is_ok());
    assert!(
        serde_json::from_str::<Value>(&deep).is_err(),
        "serde_json's own limit would refuse it"
    );
    let error = written(&nested(MAX_NESTING + 1)).unwrap_err();
    assert!(format!("{error:#}").contains("more than 192"), "{error:#}");
    assert!(written(&format!("{} x", nested(1))).is_err());
}
