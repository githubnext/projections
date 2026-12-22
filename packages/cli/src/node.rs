//! The extractor helpers for Node (`packages/cli/node`): `@githubnext/projections-sdk/extractor`, the same module the npm
//! package exports, bundled into one file, which lets a JavaScript or TypeScript extractor read its request and write
//! its extraction without handling the protocol's JSON. It is embedded in this executable and unpacked into the
//! per-user cache on first use. ECMAScript modules don't search `NODE_PATH`, so for a custom extractor whose program
//! is the bare name `node` the runner preloads `register.cjs` (`node --require`), whose resolve hook maps that one
//! specifier to the module when nothing installed resolves it: `import {request, result} from
//! '@githubnext/projections-sdk/extractor'` then works with nothing installed, from `.mjs`, `.js` and `.ts` alike. The
//! SDK the extractor's project installed, the version its lockfile pins, always comes first; the bundled one, loaded
//! through `fallback.mjs`, says on stderr that it ran ([`FALLBACK`]), and the runner records that among the
//! extraction's limitations ([`fallback_warning`]).

use std::path::{Path, PathBuf};

use anyhow::Result;

/// Where the module's directory is mounted in a container.
pub const CONTAINER_DIRECTORY: &str = "/projections/node";

/// The file `node --require` preloads, in the module's directory.
pub const PRELOAD: &str = "register.cjs";

/// What `fallback.mjs` writes to stderr, as a line of its own, as an extractor that ran with the bundled module exits.
pub const FALLBACK: &str = "warning: No @githubnext/projections-sdk is installed for this extractor, so it ran with the copy \
                            bundled with the Projections CLI. Install the SDK in its project to pin the version it runs with.";

/// The warning an extractor's run records when its `stderr` (the end the runner keeps) says it ran with the bundled
/// module, whether it wrote its extraction with `result()` or by itself.
pub fn fallback_warning(stderr: &str) -> Option<projections_extractor_sdk::Diagnostic> {
    stderr
        .lines()
        .any(|line| line.trim_end() == FALLBACK)
        .then(|| projections_extractor_sdk::Diagnostic::new(&FALLBACK["warning: ".len()..]))
}

const FILES: &[crate::cache::Entry] = &[
    ("extractor.mjs", include_bytes!("../node/extractor.mjs")),
    ("fallback.mjs", include_bytes!("../node/fallback.mjs")),
    ("hooks.mjs", include_bytes!("../node/hooks.mjs")),
    ("register.cjs", include_bytes!("../node/register.cjs")),
];

/// The directory holding the module, unpacked and verified under the cache base `base`. On Unix it is the real path,
/// with no symlinks for Node to resolve on the way, which its permission model would have to allow.
pub fn directory_in(base: &Path) -> Result<PathBuf> {
    let directory = crate::cache::unpack(base, env!("CARGO_PKG_VERSION"), FILES)?;
    #[cfg(unix)]
    let directory = directory.canonicalize()?;
    Ok(directory)
}

/// `argv` with [`PRELOAD`] in `directory` (joined with `separator`) preloaded, when its program is the bare name
/// `node`; any other argv, including a path to a Node executable, as it is. Under Node's permission model
/// (`--permission`), the module's directory is readable too, so the preload doesn't stop the extractor.
pub fn preload(argv: &[String], directory: &str, separator: char) -> Vec<String> {
    let Some((program, rest)) = argv.split_first().filter(|(program, _)| *program == "node") else {
        return argv.to_vec();
    };
    let mut preloaded = vec![program.clone(), "--require".into(), format!("{directory}{separator}{PRELOAD}")];
    if rest
        .iter()
        .any(|argument| argument == "--permission" || argument == "--experimental-permission")
    {
        preloaded.push(format!("--allow-fs-read={directory}"));
    }
    preloaded.extend(rest.iter().cloned());
    preloaded
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::process::Command;

    fn argv(parts: &[&str]) -> Vec<String> {
        parts.iter().map(|part| (*part).to_owned()).collect()
    }

    #[test]
    fn a_bare_node_preloads_the_module_and_other_programs_run_as_written() {
        assert_eq!(
            preload(&argv(&["node", "--no-warnings", "extract.mjs"]), "/cache", '/'),
            argv(&["node", "--require", "/cache/register.cjs", "--no-warnings", "extract.mjs"])
        );
        for written in [
            argv(&["python3", "x.py"]),
            argv(&["/usr/bin/node", "x.mjs"]),
            argv(&["npx", "tsx", "x.ts"]),
        ] {
            assert_eq!(preload(&written, "/cache", '/'), written);
        }
    }

    #[test]
    fn under_the_permission_model_the_module_is_readable() {
        assert_eq!(
            preload(&argv(&["node", "--permission", "--allow-fs-read=.", "x.mjs"]), "/cache", '/'),
            argv(&[
                "node",
                "--require",
                "/cache/register.cjs",
                "--allow-fs-read=/cache",
                "--permission",
                "--allow-fs-read=.",
                "x.mjs"
            ])
        );
    }

    #[test]
    fn the_module_unpacks_into_the_cache() {
        let base = tempfile::tempdir().unwrap();
        let directory = directory_in(base.path()).unwrap();
        let module = std::fs::read_to_string(directory.join("extractor.mjs")).unwrap();
        assert!(module.contains("function result("), "{module}");
        assert!(directory.join(PRELOAD).is_file());
        assert_eq!(directory_in(base.path()).unwrap(), directory, "a second use reuses it");
    }

    #[test]
    fn an_extractor_imports_the_module_with_nothing_installed() {
        let Some(node) = crate::runtime::which_in("node", &std::env::var_os("PATH").unwrap_or_default()) else {
            return;
        };
        // The former package name stays an alias: a comparison runs the extractor an older revision committed.
        for specifier in ["@githubnext/projections-sdk/extractor", "@githubnext/projections/extractor"] {
            let base = tempfile::tempdir().unwrap();
            let directory = directory_in(base.path()).unwrap();
            let project = tempfile::tempdir().unwrap();
            std::fs::write(
                project.path().join("extract.mjs"),
                "import {request, result} from 'SPECIFIER'\n\
                 result({entities: {[`project:${request.project}`]: {kind: 'project', label: request.id}}})\n"
                    .replace("SPECIFIER", specifier),
            )
            .unwrap();
            // Under the permission model, reading only the project, as a careful extractor might.
            let project_path = project.path().canonicalize().unwrap();
            let allowed = format!("--allow-fs-read={}", project_path.display());
            let mut argv = preload(
                &argv(&["node", "--permission", &allowed, "extract.mjs"]),
                directory.to_str().unwrap(),
                std::path::MAIN_SEPARATOR,
            );
            argv[0] = node.to_string_lossy().into_owned();
            // Windows may list SystemRoot in a different case. Node needs it even before it loads the extractor.
            let environment = ["PATH", "SystemRoot"]
                .into_iter()
                .filter_map(|name| std::env::var_os(name).map(|value| (name, value)));
            let mut child = Command::new(&argv[0])
                .args(&argv[1..])
                .current_dir(project.path())
                .env_clear()
                .envs(environment)
                .stdin(std::process::Stdio::piped())
                .stdout(std::process::Stdio::piped())
                .stderr(std::process::Stdio::piped())
                .spawn()
                .unwrap();
            use std::io::Write;
            child
                .stdin
                .take()
                .unwrap()
                .write_all(br#"{"protocolVersion":0,"projection":{"id":"x","definition":{}},"repository":{"root":"/r","project":"a"},"capabilities":{"trusted":true,"network":false}}"#)
                .unwrap();
            let output = child.wait_with_output().unwrap();
            assert!(output.status.success(), "{}", String::from_utf8_lossy(&output.stderr));
            assert_eq!(
                String::from_utf8(output.stdout).unwrap(),
                r#"{"protocolVersion":0,"schema":"graph/v0","entities":[{"id":"project:a","kind":"project","label":"x"}],"relationships":[]}"#
            );
            // With nothing installed, the bundled module ran, and said so last on stderr.
            let stderr = String::from_utf8(output.stderr).unwrap();
            assert_eq!(stderr.lines().last(), Some(FALLBACK), "{stderr}");
            assert!(fallback_warning(&stderr).is_some());
            assert_eq!(
                std::fs::read_dir(&directory).unwrap().count(),
                FILES.len(),
                "running the module leaves its cache directory as it was unpacked"
            );
        }
    }

    /// Runs `extract.mjs` in `project` with `node`, given `register` before it, and returns its stdout and stderr, or
    /// its stderr when it failed.
    fn run_node(node: &Path, register: &[String], project: &Path) -> Result<(String, String), String> {
        let output = Command::new(node)
            .args(register)
            .arg("extract.mjs")
            .current_dir(project)
            .stdin(std::process::Stdio::null())
            .output()
            .unwrap();
        let stderr = String::from_utf8_lossy(&output.stderr).into_owned();
        if output.status.success() {
            Ok((String::from_utf8(output.stdout).unwrap(), stderr))
        } else {
            Err(stderr)
        }
    }

    #[test]
    fn an_installed_sdk_comes_first_and_the_bundled_one_only_when_there_is_none() {
        let Some(node) = crate::runtime::which_in("node", &std::env::var_os("PATH").unwrap_or_default()) else {
            return;
        };
        let base = tempfile::tempdir().unwrap();
        let directory = directory_in(base.path()).unwrap();
        let url = |name: &str| {
            let path = directory.join(name).to_string_lossy().replace('\\', "/");
            format!("file://{}{path}", if path.starts_with('/') { "" } else { "/" })
        };
        // The preload, which registers in-thread hooks on this Node, and hooks.mjs, run as Node before 22.15 runs it.
        let off_thread = format!(
            "data:text/javascript,import {{register}} from 'node:module'; register({hooks:?}, \
             {{data: {{specifiers: ['@githubnext/projections-sdk/extractor'], url: {fallback:?}, \
             missing: ['ERR_MODULE_NOT_FOUND', 'MODULE_NOT_FOUND']}}}})",
            hooks = url("hooks.mjs"),
            fallback = url("fallback.mjs"),
        );
        let registrations = [
            argv(&["--require", directory.join(PRELOAD).to_str().unwrap()]),
            argv(&["--no-warnings", "--import", &off_thread]),
        ];
        for register in &registrations {
            let project = tempfile::tempdir().unwrap();
            std::fs::write(
                project.path().join("extract.mjs"),
                // Its stderr doesn't end its last line, which the fallback's notice still starts a line after.
                "import * as sdk from '@githubnext/projections-sdk/extractor'\n\
                 process.stdout.write(sdk.pinned ?? typeof sdk.result)\n\
                 process.stderr.write('progress')\n",
            )
            .unwrap();
            let (stdout, stderr) = run_node(&node, register, project.path()).unwrap();
            assert_eq!(stdout, "function", "with nothing installed, the bundled module: {register:?}");
            assert!(fallback_warning(&stderr).is_some(), "{register:?}: {stderr}");

            // A stand-in for an older SDK than the one bundled, as the project's lockfile might pin.
            let sdk = project.path().join("node_modules/@githubnext/projections-sdk");
            std::fs::create_dir_all(&sdk).unwrap();
            std::fs::write(
                sdk.join("package.json"),
                r#"{"name":"@githubnext/projections-sdk","version":"0.1.0","type":"module","exports":{"./extractor":"./extractor.mjs"}}"#,
            )
            .unwrap();
            std::fs::write(sdk.join("extractor.mjs"), "export const pinned = 'installed'\n").unwrap();
            let (stdout, stderr) = run_node(&node, register, project.path()).unwrap();
            assert_eq!(stdout, "installed", "{register:?}");
            assert!(fallback_warning(&stderr).is_none(), "{register:?}: {stderr}");

            // An installed SDK that doesn't resolve, such as an unbuilt one, fails as it would without the runner.
            std::fs::remove_file(sdk.join("extractor.mjs")).unwrap();
            let stderr = run_node(&node, register, project.path()).unwrap_err();
            assert!(stderr.contains("ERR_MODULE_NOT_FOUND"), "{register:?}: {stderr}");
            assert!(fallback_warning(&stderr).is_none(), "{register:?}: {stderr}");
        }
    }

    #[test]
    fn the_runner_finds_the_line_the_fallback_writes() {
        let module = String::from_utf8_lossy(FILES.iter().find(|(name, _)| *name == "fallback.mjs").unwrap().1);
        assert!(module.contains(&format!("'\\n{FALLBACK}\\n'")), "{module}");
        let warning = fallback_warning(&format!("noise\r\n{FALLBACK}\r\n")).unwrap();
        assert_eq!(warning.message, &FALLBACK["warning: ".len()..]);
        assert!(fallback_warning("warning: something else\n").is_none());
    }

    #[test]
    fn the_notice_waits_out_a_full_stderr() {
        let Some(node) = crate::runtime::which_in("node", &std::env::var_os("PATH").unwrap_or_default()) else {
            return;
        };
        let base = tempfile::tempdir().unwrap();
        let directory = directory_in(base.path()).unwrap();
        let project = tempfile::tempdir().unwrap();
        // More than a pipe holds, still queued when the extractor exits at once.
        std::fs::write(
            project.path().join("extract.mjs"),
            "import '@githubnext/projections-sdk/extractor'\n\
             process.stderr.write('x'.repeat(1 << 20))\n\
             process.exit(0)\n",
        )
        .unwrap();
        let child = Command::new(&node)
            .args(["--require", directory.join(PRELOAD).to_str().unwrap(), "extract.mjs"])
            .current_dir(project.path())
            .stdin(std::process::Stdio::null())
            .stdout(std::process::Stdio::null())
            .stderr(std::process::Stdio::piped())
            .spawn()
            .unwrap();
        // The pipe fills before anything reads it.
        std::thread::sleep(std::time::Duration::from_millis(500));
        let output = child.wait_with_output().unwrap();
        assert!(output.status.success());
        assert!(fallback_warning(&String::from_utf8_lossy(&output.stderr)).is_some());
    }
}
