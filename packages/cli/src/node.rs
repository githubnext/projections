//! The extractor helpers for Node (`packages/cli/node`): `@githubnext/projections-sdk/extractor`, the same module the npm
//! package exports, bundled into one file, which lets a JavaScript or TypeScript extractor read its request and write
//! its extraction without handling the protocol's JSON. It is embedded in this executable and unpacked into the
//! per-user cache on first use. ECMAScript modules don't search `NODE_PATH`, so for a custom extractor whose program
//! is the bare name `node` the runner preloads `register.cjs` (`node --require`), whose resolve hook maps that one
//! specifier to the module when nothing installed resolves it: `import {request, result} from
//! '@githubnext/projections-sdk/extractor'` then works with nothing installed, from `.mjs`, `.js` and `.ts` alike. The
//! SDK the extractor's project installed, the version its lockfile pins, always comes first; the bundled one, loaded
//! through `fallback.mjs`, warns that it ran, so the extraction's limitations say so.

use std::path::{Path, PathBuf};

use anyhow::Result;

/// Where the module's directory is mounted in a container.
pub const CONTAINER_DIRECTORY: &str = "/projections/node";

/// The file `node --require` preloads, in the module's directory.
pub const PRELOAD: &str = "register.cjs";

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
            // With nothing installed, the bundled module ran, and its warning travels beside the extraction.
            let written: serde_json::Value = serde_json::from_slice(&output.stdout).unwrap();
            assert_eq!(
                written["entities"],
                serde_json::json!([{"id": "project:a", "kind": "project", "label": "x"}])
            );
            let warning = written["warnings"][0]["message"].as_str().unwrap_or_default();
            assert!(warning.contains("ran with the copy bundled with the Projections CLI"), "{written}");
            assert_eq!(
                std::fs::read_dir(&directory).unwrap().count(),
                FILES.len(),
                "running the module leaves its cache directory as it was unpacked"
            );
        }
    }
}
