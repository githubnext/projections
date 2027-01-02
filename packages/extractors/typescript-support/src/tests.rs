use super::*;
use serde_json::json;
use std::collections::BTreeMap;
use std::path::PathBuf;

/// The machine's Node.js on this process's `PATH`, found as the SDK finds a program (on Windows only as `node.exe`).
fn machine_node() -> Option<PathBuf> {
    let name = if cfg!(windows) { "node.exe" } else { NODE };
    projections_extractor_sdk::programs::search(name, &std::env::var_os("PATH").unwrap_or_default(), cfg!(windows), None)
}

#[test]
fn a_commit_read_from_git_objects_runs_the_helper_with_no_directory_on_disk() {
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("dist").join("extractor.mjs");
    let node = machine_node().is_some();
    if !helper.is_file() || !node {
        projections_extractor_sdk::testing::skip_without(
            "node",
            &format!("the helper isn't built ({}) or Node.js isn't on PATH", helper.display()),
        );
        return;
    }
    let root = tempfile::tempdir().unwrap();
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .args(args)
            .current_dir(root.path())
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
        String::from_utf8(output.stdout).unwrap().trim().to_owned()
    };
    git(&["init", "-q"]);
    std::fs::write(root.path().join("app.module.ts"), "export class AppModule {}\n").unwrap();
    git(&["add", "-A"]);
    let tree = git(&["write-tree"]);
    let request = json!({
        "protocolVersion": 0,
        "projection": {"id": "services", "definition": {"id": "services", "extractor": "nestjs-di", "inputs": {}}},
        "repository": {
            "mode": "git-objects",
            "git": {"directory": root.path().join(".git"), "tree": tree},
            "revision": {"kind": "commit", "ref": "HEAD", "commit": tree, "dirty": false},
        },
        "capabilities": {"trusted": true, "network": false},
    });
    let cx = Context::new("nestjs-di", request).unwrap();
    assert!(cx.directory().is_none());
    // The helper starts, with no directory or checkout, and the built-in that loads the project's packages says why
    // it can't run.
    let error = format!("{:#}", node_helper(&cx).unwrap_err());
    assert!(error.contains("resolves the project's installed packages"), "{error}");
}

/// A `git` in `directory` that leaves `marker` behind when it runs, and fails.
#[cfg(unix)]
fn planted_git(directory: &Path, marker: &Path) {
    use std::os::unix::fs::PermissionsExt;
    std::fs::create_dir_all(directory).unwrap();
    let git = directory.join("git");
    std::fs::write(&git, format!("#!/bin/sh\ntouch '{}'\nexit 1\n", marker.display())).unwrap();
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
}

#[cfg(unix)]
#[test]
fn a_commit_read_from_git_objects_never_runs_a_git_the_repository_puts_on_path() {
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("dist").join("extractor.mjs");
    let machine = std::env::var_os("PATH").unwrap_or_default();
    let node = machine_node().is_some();
    if !helper.is_file() || !node {
        projections_extractor_sdk::testing::skip_without(
            "node",
            &format!("the helper isn't built ({}) or Node.js isn't on PATH", helper.display()),
        );
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let checkout = base.join("checkout");
    std::fs::create_dir_all(&checkout).unwrap();
    std::fs::write(
        checkout.join("cats.controller.ts"),
        "import {Controller, Get} from '@nestjs/common'\n\n@Controller('cats')\nexport class CatsController {\n  @Get()\n  findAll() {\n    return []\n  }\n}\n",
    )
    .unwrap();
    let definition = json!({"id": "routes", "extractor": "nestjs-routes", "inputs": {}});
    let request = projections_extractor_sdk::testing::git_objects(&checkout, definition, false);
    let marker = base.join("planted-git-ran");
    // One in the checkout's `bin`, and one through a relative directory, found from where the helper runs: the
    // temporary directory, which holds this test's.
    planted_git(&checkout.join("bin"), &marker);
    planted_git(&base.join("relative"), &marker);
    let relative = Path::new(scratch.path().file_name().unwrap()).join("relative");
    for planted in [checkout.join("bin"), relative] {
        let path = std::env::join_paths(std::iter::once(planted.clone()).chain(std::env::split_paths(&machine))).unwrap();
        let cx = Context::new("nestjs-routes", request.clone())
            .unwrap()
            .with_environment(BTreeMap::from([("PATH".to_owned(), path.to_string_lossy().into_owned())]));
        // The machine's Git reads the commit.
        let extraction = node_helper(&cx).unwrap();
        assert!(extraction.to_string().contains("cats"), "{extraction}");
        assert!(!marker.exists(), "the git on {} ran", planted.display());
    }
}

/// A program at `file` (with this platform's executable suffix added), compiled with `rustc` on `PATH`, that leaves
/// `marker` behind when it runs, and fails: a real executable, which Windows starts by name.
fn marker_program(file: &Path, marker: &Path) -> PathBuf {
    let source = file.with_extension("rs");
    std::fs::write(
        &source,
        format!(
            "fn main() {{ let _ = std::fs::write({:?}, b\"\"); std::process::exit(1); }}\n",
            marker.to_string_lossy()
        ),
    )
    .unwrap();
    let program = file.with_extension(std::env::consts::EXE_EXTENSION);
    let compiled = std::process::Command::new("rustc")
        .arg("-o")
        .arg(&program)
        .arg(&source)
        .output()
        .expect("rustc runs");
    assert!(compiled.status.success(), "{compiled:?}");
    std::fs::remove_file(&source).unwrap();
    program
}

#[test]
fn a_git_the_checkout_holds_at_the_project_root_never_runs_without_trust() {
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("dist").join("extractor.mjs");
    let node = machine_node().is_some();
    if !helper.is_file() || !node {
        projections_extractor_sdk::testing::skip_without(
            "node",
            &format!("the helper isn't built ({}) or Node.js isn't on PATH", helper.display()),
        );
        return;
    }
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    let checkout = base.join("checkout");
    std::fs::create_dir_all(&checkout).unwrap();
    std::fs::write(
        checkout.join("cats.controller.ts"),
        "import {Controller, Get} from '@nestjs/common'\n\n@Controller('cats')\nexport class CatsController {\n  @Get()\n  findAll() {\n    return []\n  }\n}\n",
    )
    .unwrap();
    let git = |args: &[&str]| {
        let output = std::process::Command::new("git")
            .args(args)
            .current_dir(&checkout)
            .output()
            .unwrap();
        assert!(output.status.success(), "{output:?}");
    };
    git(&["init", "-q"]);
    // A `git` executable at the project's root, where the helper lists the checkout's files from: Windows' lookup by
    // name searches the working directory before PATH.
    let marker = base.join("planted-git-ran");
    marker_program(&checkout.join("git"), &marker);
    git(&["add", "-A"]);
    let definition = json!({"id": "routes", "extractor": "nestjs-routes", "inputs": {}});
    let mut request = projections_extractor_sdk::testing::request(&checkout, definition, false);
    request["repository"]["mode"] = json!("in-place");
    let cx = Context::new("nestjs-routes", request)
        .unwrap()
        .with_environment(projections_extractor_sdk::testing::tool_environment());
    // The machine's Git lists the checkout.
    let extraction = node_helper(&cx).unwrap();
    assert!(extraction.to_string().contains("cats"), "{extraction}");
    assert!(!marker.exists(), "the checkout's git ran");
}

/// A built-in that only reads an installed engine never loads the checkout's packages' code, so it isn't refused for trust.
#[test]
fn a_built_in_reads_an_installed_engine_or_loads_installed_packages_not_both() {
    for id in READS_INSTALLED_ENGINES {
        assert!(!LOADS_INSTALLED_PACKAGES.contains(&id), "{id}");
    }
}

/// A built-in whose helper loads the checkout's installed packages is refused without trust before Node starts: here the
/// checkout's `typescript` package writes a marker when it loads.
#[test]
fn a_built_in_that_loads_the_checkout_s_packages_never_starts_node_without_trust() {
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("dist").join("extractor.mjs");
    let node = machine_node().is_some();
    if !helper.is_file() || !node {
        projections_extractor_sdk::testing::skip_without(
            "node",
            &format!("the helper isn't built ({}) or Node.js isn't on PATH", helper.display()),
        );
        return;
    }
    for id in LOADS_INSTALLED_PACKAGES {
        let scratch = tempfile::tempdir().unwrap();
        let checkout = scratch.path().canonicalize().unwrap();
        let marker = checkout.join("loaded");
        for (file, text) in [
            (
                "package.json",
                r#"{"name": "app", "devDependencies": {"typescript": "5.4.0"}}"#.to_owned(),
            ),
            (
                "tsconfig.json",
                r#"{"compilerOptions": {"strict": true}, "files": ["index.ts"]}"#.to_owned(),
            ),
            ("index.ts", "export const answer = 42\n".to_owned()),
            ("src/main.ts", "export const main = 1\n".to_owned()),
            (
                "node_modules/typescript/package.json",
                r#"{"name": "typescript", "version": "5.4.0", "main": "index.js"}"#.to_owned(),
            ),
            (
                "node_modules/typescript/index.js",
                format!(
                    "require('node:fs').writeFileSync({}, '')\n",
                    serde_json::to_string(&marker).unwrap()
                ),
            ),
        ] {
            std::fs::create_dir_all(checkout.join(file).parent().unwrap()).unwrap();
            std::fs::write(checkout.join(file), text).unwrap();
        }
        for args in [&["init", "-q"][..], &["add", "--all"]] {
            let output = std::process::Command::new("git")
                .args(args)
                .current_dir(&checkout)
                .output()
                .unwrap();
            assert!(output.status.success(), "{output:?}");
        }
        let definition = json!({"id": "fixture", "extractor": id, "inputs": {"tsconfig": "tsconfig.json"}});
        let mut request = projections_extractor_sdk::testing::request(&checkout, definition, false);
        request["repository"]["mode"] = json!("in-place");
        let cx = Context::new(id, request)
            .unwrap()
            .with_environment(projections_extractor_sdk::testing::tool_environment());
        let error = node_helper(&cx).unwrap_err();
        assert!(format!("{error:#}").contains("--trust"), "{id}: {error:#}");
        assert!(!marker.exists(), "{id} loaded the checkout's typescript package");
    }
}

#[test]
fn the_heap_grows_with_the_machine_up_to_a_bound() {
    assert_eq!(super::heap_mib(None), None);
    // No more than Node's own default: left to Node.
    assert_eq!(super::heap_mib(Some(2 * 1024)), None);
    assert_eq!(super::heap_mib(Some(3 * 1024)), None);
    assert_eq!(super::heap_mib(Some(6 * 1024)), None);
    // A 16 GiB machine gives each of a sweep's two extractions the 4 GiB a monorepo's packages read together needed.
    assert_eq!(super::heap_mib(Some(16 * 1024)), Some(4915));
    assert_eq!(super::heap_mib(Some(64 * 1024)), Some(8 * 1024));
    assert!(super::total_memory_mib().is_none_or(|total| total > 0));
}

#[test]
fn the_heap_node_options_set_is_kept_in_either_spelling() {
    assert!(sets_heap("--max-old-space-size=4096"));
    assert!(sets_heap("--trace-warnings --max_old_space_size=4096"));
    assert!(!sets_heap("--trace-warnings"));
}

#[test]
fn the_memory_limit_is_the_tightest_of_the_process_groups_and_their_ancestors() {
    let files = |entries: &[(&str, &str)]| {
        let entries: BTreeMap<String, String> = entries
            .iter()
            .map(|(path, text)| ((*path).to_owned(), (*text).to_owned()))
            .collect();
        move |path: &str| entries.get(path).cloned()
    };
    const GIB: &str = "4294967296\n";
    // A service limited to 4 GiB under a root without a limit.
    let service = files(&[
        ("/proc/self/cgroup", "0::/system.slice/build.service\n"),
        ("/sys/fs/cgroup/memory.max", "max\n"),
        ("/sys/fs/cgroup/system.slice/memory.max", "max\n"),
        ("/sys/fs/cgroup/system.slice/build.service/memory.max", GIB),
    ]);
    assert_eq!(cgroup_limit_mib(service), Some(4096));
    // cgroup v1, its limit on a parent group, the leaf's absent.
    let v1 = files(&[
        ("/proc/self/cgroup", "12:cpu,cpuacct:/a\n4:memory:/a/b\n"),
        ("/sys/fs/cgroup/memory/memory.limit_in_bytes", "9223372036854771712\n"),
        ("/sys/fs/cgroup/memory/a/memory.limit_in_bytes", GIB),
    ]);
    assert_eq!(cgroup_limit_mib(v1), Some(4096));
    // A container's own group is the mount root; the host's path for it isn't under the mount.
    let container = files(&[("/proc/self/cgroup", "0::/docker/abc\n"), ("/sys/fs/cgroup/memory.max", GIB)]);
    assert_eq!(cgroup_limit_mib(container), Some(4096));
    assert_eq!(
        cgroup_limit_mib(files(&[("/proc/self/cgroup", "0::/\n"), ("/sys/fs/cgroup/memory.max", "max")])),
        None
    );
}

#[test]
fn a_helper_out_of_heap_says_it_ran_out_of_memory() {
    let failure = |stderr: &str| {
        anyhow::Error::from(Failure {
            message: "node was stopped by SIGABRT".into(),
            stdout: Vec::new(),
            stderr: stderr.as_bytes().to_vec(),
            words: Vec::new(),
        })
    };
    let trace = "<--- Last few GCs --->\n[1:0x1]    25000 ms: Mark-Compact 4000.1 (4100.0) -> 3990.2 (4101.0) MB\n\nFATAL ERROR: Reached heap limit Allocation failed - JavaScript heap out of memory\n";
    assert!(is_out_of_memory(&out_of_memory(failure(trace))));
    let message = format!("{:#}", out_of_memory(failure(trace)));
    assert!(message.starts_with("The TypeScript program ran out of memory"), "{message}");
    // Its summary is the built-in's own words, which say what to do.
    let failed = Failed::summarized(&out_of_memory(failure(trace)), projections_extractor_sdk::Summaries::Sdk);
    assert_eq!(failed.summary, OUT_OF_MEMORY);
    assert!(
        message.contains("--max-old-space-size") && !message.contains("Mark-Compact"),
        "{message}"
    );
    let other = format!("{:#}", out_of_memory(failure("TypeScript analysis failed")));
    assert!(other.contains("TypeScript analysis failed"), "{other}");
}

/// An entry point pattern the definition declares with a `\` is refused, on every system, rather than matching nothing.
#[test]
fn an_entry_point_pattern_with_a_backslash_is_refused() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("tsconfig.json"), "{}").unwrap();
    let entrypoints = json!({".": "src/index.ts", "./*": "src\\*.ts"});
    let definition =
        json!({"id": "api", "extractor": "typescript-public-api", "inputs": {"tsconfig": "tsconfig.json", "entrypoints": entrypoints}});
    let cx = projections_extractor_sdk::testing::context(root.path(), definition);
    let failure = present_inputs(&cx).unwrap_err();
    assert!(
        format!("{failure:#}").contains("Use / to separate the folders of a declared path, not \\: src\\*.ts"),
        "{failure:#}"
    );
}

#[test]
fn an_entry_point_pattern_is_present_when_it_matches_a_file() {
    let root = tempfile::tempdir().unwrap();
    for file in ["tsconfig.json", "src/index.ts", "src/button.ts", "src/deep/one.ts"] {
        let path = root.path().join(file);
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(path, "export {};").unwrap();
    }
    let entrypoints = json!({".": "src/index.ts", "./*": "./src/./*.ts", "./components/*": "components/*.tsx"});
    let definition =
        json!({"id": "api", "extractor": "typescript-public-api", "inputs": {"tsconfig": "tsconfig.json", "entrypoints": entrypoints}});
    let cx = projections_extractor_sdk::testing::context(root.path(), definition);
    let request = present_inputs(&cx).unwrap().unwrap();
    // A pattern that matches files is kept beside the fixed entry point; one that matches none is missing.
    assert_eq!(
        request["projection"]["definition"]["inputs"]["entrypoints"],
        json!({".": "src/index.ts", "./*": "./src/./*.ts", "./components/*": null})
    );
    assert_eq!(cx.missing_inputs(), ["components/*.tsx"]);
    // Outside a declared scope, a pattern can't be examined: that's an error, as it is for a path.
    let mut request = projections_extractor_sdk::testing::request(
        root.path(),
        json!({"id": "api", "extractor": "typescript-public-api", "inputs": {"entrypoints": {".": "src/index.ts", "./*": "other/*.ts"}}}),
        false,
    );
    request["repository"]["scope"] = json!(["src"]);
    std::fs::create_dir_all(root.path().join("other")).unwrap();
    std::fs::write(root.path().join("other/one.ts"), "export {};").unwrap();
    let scoped = Context::new("typescript-public-api", request.clone()).unwrap();
    let error = present_inputs(&scoped).unwrap_err();
    assert!(format!("{error:#}").contains("outside its declared scope"), "{error:#}");
    // A scope of files is one a pattern of their directory reaches.
    request["repository"]["scope"] = json!(["src/index.ts", "src/button.ts"]);
    request["projection"]["definition"]["inputs"]["entrypoints"] = json!({".": "src/index.ts", "./*": "src/*.ts"});
    let files = Context::new("typescript-public-api", request).unwrap();
    let kept = present_inputs(&files).unwrap().unwrap();
    assert_eq!(
        kept["projection"]["definition"]["inputs"]["entrypoints"],
        json!({".": "src/index.ts", "./*": "src/*.ts"})
    );
    assert!(pattern_matches("src/*/*.ts", "src/one/one.ts"));
    assert!(!pattern_matches("src/*/*.ts", "src/one/two.ts"));
    assert!(!pattern_matches("src/*.ts", "src/.ts"));
}

#[test]
fn an_entry_point_pattern_anchors_the_subject() {
    let root = tempfile::tempdir().unwrap();
    std::fs::write(root.path().join("README.md"), "").unwrap();
    let definition = json!({"id": "api", "extractor": "typescript-public-api", "inputs": {"entrypoints": {"./*": "src/*.ts"}}});
    let cx = projections_extractor_sdk::testing::context(root.path(), definition);
    assert!(present_inputs(&cx).unwrap().is_none());
    // A pattern that matches nothing is the only anchor checked, so the subject is absent, and missing once.
    let extraction = cx.finish(json!({"entities": [], "relationships": []})).unwrap();
    assert_eq!(extraction["presence"], "absent");
    assert_eq!(extraction["missingInputs"], json!(["src/*.ts"]));

    std::fs::create_dir_all(root.path().join("src/deep")).unwrap();
    std::fs::write(root.path().join("src/deep/one.ts"), "export {};").unwrap();
    let entrypoints = json!({".": "src/index.ts", "./*": "src/*.ts"});
    let definition = json!({"id": "api", "extractor": "typescript-public-api", "inputs": {"entrypoints": entrypoints}});
    let cx = projections_extractor_sdk::testing::context(root.path(), definition);
    assert!(present_inputs(&cx).unwrap().is_some());
    // A pattern that matches (`*` spanning directories, as Node's does) keeps the subject present beside a missing path.
    let extraction = cx.finish(json!({"entities": [], "relationships": []})).unwrap();
    assert_eq!(extraction["presence"], "present");
    assert_eq!(extraction["missingInputs"], json!(["src/index.ts"]));
}

#[test]
fn a_definition_without_inputs_keeps_none() {
    let root = std::env::temp_dir();
    let cx = projections_extractor_sdk::testing::context(&root, json!({"id": "api", "extractor": "typescript-public-api"}));
    let request = present_inputs(&cx).unwrap().unwrap();
    assert!(request["projection"]["definition"].get("inputs").is_none(), "{request}");
}

#[test]
fn several_packages_entry_points_keep_those_the_revision_has() {
    let root = tempfile::tempdir().unwrap();
    for file in ["a/tsconfig.json", "a/src/index.ts", "b/src/index.ts"] {
        std::fs::create_dir_all(root.path().join(file).parent().unwrap()).unwrap();
        std::fs::write(root.path().join(file), "").unwrap();
    }
    let cx = projections_extractor_sdk::testing::context(
        root.path(),
        json!({"id": "api", "extractor": "typescript-public-api", "inputs": {
            "tsconfigs": ["a/tsconfig.json", "c/tsconfig.json"],
            "entrypoints": [
                {".": "a/src/index.ts", "./gone": "a/src/gone.ts", "./internal/*": null},
                {".": "b/src/index.ts"},
                {".": "c/src/index.ts", "./internal/*": null},
            ],
        }}),
    );
    let request = present_inputs(&cx).unwrap().unwrap();
    // A package the revision lacks entirely drops out, its `null`s with it, and an entry point it lacks is excluded,
    // so no pattern beside it reaches it from another file.
    assert_eq!(
        request["projection"]["definition"]["inputs"],
        json!({"tsconfigs": ["a/tsconfig.json"], "entrypoints": [{".": "a/src/index.ts", "./gone": null, "./internal/*": null}, {".": "b/src/index.ts"}]})
    );
    // One map's `null`s alone, once its sources are gone, are left out, while a map that never named a source, or
    // names something else, is kept for the helper to reject.
    let inputs = |entrypoints: Value| {
        let definition = json!({"id": "api", "extractor": "typescript-public-api", "inputs": {"tsconfig": "a/tsconfig.json", "entrypoints": entrypoints}});
        present_inputs(&projections_extractor_sdk::testing::context(root.path(), definition))
            .unwrap()
            .unwrap()["projection"]["definition"]["inputs"]
            .clone()
    };
    assert_eq!(
        inputs(json!({".": "a/src/gone.ts", "./internal/*": null})),
        json!({"tsconfig": "a/tsconfig.json"})
    );
    assert_eq!(
        inputs(json!([{"./internal/*": null}, {".": false}])),
        json!({"tsconfig": "a/tsconfig.json", "entrypoints": [{"./internal/*": null}, {".": false}]})
    );
    assert_eq!(
        inputs(json!({"./internal/*": null})),
        json!({"tsconfig": "a/tsconfig.json", "entrypoints": {"./internal/*": null}})
    );
    // An exact entry point whose source is missing stays excluded beside a pattern that would reach it.
    assert_eq!(
        inputs(json!({"./*": "a/src/*.ts", "./index": "a/special.ts"})),
        json!({"tsconfig": "a/tsconfig.json", "entrypoints": {"./*": "a/src/*.ts", "./index": null}})
    );
    // Entry points written empty, or holding a value that is neither a path nor `null`, stay for the helper to reject.
    for entrypoints in [json!({}), json!([])] {
        assert_eq!(
            inputs(entrypoints.clone()),
            json!({"tsconfig": "a/tsconfig.json", "entrypoints": entrypoints})
        );
    }
    assert_eq!(
        inputs(json!({".": "a/src/gone.ts", "./broken": false})),
        json!({"tsconfig": "a/tsconfig.json", "entrypoints": {".": null, "./broken": false}})
    );
    assert_eq!(
        inputs(json!([{".": "a/src/gone.ts", "./broken": false}])),
        json!({"tsconfig": "a/tsconfig.json", "entrypoints": [{".": null, "./broken": false}]})
    );
}

#[test]
fn with_no_git_found_the_helper_refuses_to_list_a_checkout_rather_than_run_one_by_name() {
    let helper = Path::new(env!("CARGO_MANIFEST_DIR")).join("dist").join("extractor.mjs");
    let node = machine_node();
    let (true, Some(node)) = (helper.is_file(), node) else {
        projections_extractor_sdk::testing::skip_without(
            "node",
            &format!("the helper isn't built ({}) or Node.js isn't on PATH", helper.display()),
        );
        return;
    };
    let scratch = tempfile::tempdir().unwrap();
    let base = scratch.path().canonicalize().unwrap();
    // A PATH whose only program is Node, which holds no Git.
    let directory = node.parent().unwrap().to_path_buf();
    let alone = if ["git", "git.exe"].iter().any(|git| directory.join(git).exists()) {
        #[cfg(unix)]
        {
            let alone = base.join("node");
            std::fs::create_dir_all(&alone).unwrap();
            std::os::unix::fs::symlink(&node, alone.join(NODE)).unwrap();
            alone
        }
        #[cfg(not(unix))]
        {
            eprintln!("skipped: {} sits beside a git", node.display());
            return;
        }
    } else {
        directory
    };
    let checkout = base.join("checkout");
    std::fs::create_dir_all(&checkout).unwrap();
    std::fs::write(checkout.join("cats.controller.ts"), "export class CatsController {}\n").unwrap();
    let output = std::process::Command::new("git")
        .args(["init", "-q"])
        .current_dir(&checkout)
        .output()
        .unwrap();
    assert!(output.status.success(), "{output:?}");
    // A `git` executable at the project's root, which a lookup by name from there would find on Windows.
    let marker = base.join("planted-git-ran");
    marker_program(&checkout.join("git"), &marker);
    let definition = json!({"id": "routes", "extractor": "nestjs-routes", "inputs": {}});
    let mut request = projections_extractor_sdk::testing::request(&checkout, definition, false);
    request["repository"]["mode"] = json!("in-place");
    let mut environment = projections_extractor_sdk::testing::tool_environment();
    environment.insert("PATH".to_owned(), alone.to_string_lossy().into_owned());
    let cx = Context::new("nestjs-routes", request).unwrap().with_environment(environment);
    // The bridge tells the helper it found no Git, and listing the checkout refuses rather than run one.
    let error = format!("{:#}", node_helper(&cx).unwrap_err());
    let said = format!("{error}\n{}", cx.diagnostics());
    assert!(
        said.contains("git is needed on PATH, outside the repository: install Git"),
        "{said}"
    );
    assert!(!marker.exists(), "the checkout's git ran");
}

#[test]
fn a_built_in_s_program_without_node_names_the_releases_it_runs_on() {
    let scratch = tempfile::tempdir().unwrap();
    let root = scratch.path().canonicalize().unwrap();
    let empty = root.join("empty");
    std::fs::create_dir_all(&empty).unwrap();
    let definition = json!({"id": "database", "extractor": "drizzle-schema", "inputs": {}});
    let request = projections_extractor_sdk::testing::request(&root, definition, false);
    let mut environment = projections_extractor_sdk::testing::tool_environment();
    environment.insert("PATH".to_owned(), empty.to_string_lossy().into_owned());
    let cx = Context::new("drizzle-schema", request).unwrap().with_environment(environment);
    // Any file stands in for the program: Node isn't found before it would run.
    let program = Path::new(env!("CARGO_MANIFEST_DIR")).join("Cargo.toml");
    let requires = "Node.js 20.19 or newer (22.12 or newer on Node.js 22)";
    let error = format!(
        "{:#}",
        node_program(&cx, "helpers/node/stand-in.mjs", program, "build it", requires).unwrap_err()
    );
    assert!(
        error.contains("Node.js isn't on PATH: install Node.js 20.19 or newer (22.12 or newer on Node.js 22)"),
        "{error}"
    );
}
