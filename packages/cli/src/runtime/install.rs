//! The runner's own install of a commit's Node packages. When the repository
//! declares no prepare steps, a trusted extractor that reads the project's
//! installed Node packages examines a commit in a workspace, and a JavaScript
//! lockfile governing the project differs from the working tree's, the
//! workspace installs that commit's packages with scripts disabled before the
//! extractor runs. Each install is a prepare step recorded in the workspace, so
//! it runs again only when its lockfile changes. A lockfile that matches the
//! working tree's borrows the working tree's installation instead.

use std::collections::BTreeSet;
use std::path::Path;

use serde_json::Value;

use super::{Runner, revision::Revision};
use crate::environment::{Environment, Step};

/// JavaScript lockfiles, in the order one is chosen when a directory holds several.
const LOCKFILES: [&str; 6] = [
    "bun.lock",
    "bun.lockb",
    "pnpm-lock.yaml",
    "yarn.lock",
    "package-lock.json",
    "npm-shrinkwrap.json",
];

/// Programs that run a custom extractor on the project's Node packages.
const NODE_PROGRAMS: [&str; 6] = ["node", "npx", "tsx", "ts-node", "bun", "bunx"];

/// What an install receives besides the variables every prepare step does:
/// package managers' registries, caches and certificates.
const VARIABLES: [&str; 14] = [
    "NPM_CONFIG_REGISTRY",
    "npm_config_registry",
    "NPM_CONFIG_USERCONFIG",
    "npm_config_userconfig",
    "NPM_CONFIG_CACHE",
    "npm_config_cache",
    "YARN_REGISTRY",
    "YARN_NPM_REGISTRY_SERVER",
    "YARN_CACHE_FOLDER",
    "PNPM_HOME",
    "BUN_INSTALL",
    "BUN_INSTALL_CACHE_DIR",
    "COREPACK_HOME",
    "NODE_EXTRA_CA_CERTS",
];

/// The longest an install may run: fifteen minutes.
const TIMEOUT_MS: u64 = 900_000;

/// The installs a commit needs: one prepare step per lockfile that governs
/// the project, and the ones among them that differ from the working tree's.
pub(super) struct Install {
    pub(super) environment: Environment,
    pub(super) differing: Vec<String>,
}

impl Install {
    /// The commands it runs, each with its lockfile: `npm ci --ignore-scripts … (package-lock.json)`.
    pub(super) fn commands(&self) -> String {
        self.environment
            .prepare
            .iter()
            .map(|step| format!("{} ({})", step.run.join(" "), step.key.join(", ")))
            .collect::<Vec<_>>()
            .join("; ")
    }
}

/// Whether `definition`'s extractor reads the project's installed Node
/// packages: a built-in that uses the project's TypeScript, or a custom
/// command that Node or Bun runs.
pub(super) fn reads_node_packages(definition: &Value) -> bool {
    match &definition["extractor"] {
        Value::String(id) => crate::extractors::reads_node_packages(id),
        extractor => extractor["command"][0].as_str().is_some_and(|program| {
            Path::new(program)
                .file_stem()
                .and_then(|name| name.to_str())
                .is_some_and(|name| NODE_PROGRAMS.contains(&name))
        }),
    }
}

/// The command that installs `lockfile`'s packages with scripts disabled.
/// Yarn 2 and later (a `.yarnrc.yml` beside the lockfile) take other flags.
fn command(lockfile: &str, berry: bool) -> Vec<String> {
    let name = lockfile.rsplit('/').next().unwrap_or(lockfile);
    let argv: &[&str] = match name {
        "bun.lock" | "bun.lockb" => &["bun", "install", "--frozen-lockfile", "--ignore-scripts"],
        "pnpm-lock.yaml" => &["pnpm", "install", "--frozen-lockfile", "--ignore-scripts", "--prefer-offline"],
        "yarn.lock" if berry => &["yarn", "install", "--immutable", "--mode=skip-build"],
        "yarn.lock" => &[
            "yarn",
            "install",
            "--frozen-lockfile",
            "--ignore-scripts",
            "--prefer-offline",
            "--non-interactive",
        ],
        _ => &["npm", "ci", "--ignore-scripts", "--prefer-offline", "--no-audit", "--no-fund"],
    };
    argv.iter().map(|part| (*part).to_owned()).collect()
}

/// `directory` (repository-relative) and each directory above it, up to the root (`""`).
fn ancestors(directory: &str) -> impl Iterator<Item = &str> {
    let mut next = Some(directory.trim_end_matches('/'));
    std::iter::from_fn(move || {
        let current = next?;
        next = (!current.is_empty()).then(|| current.rsplit_once('/').map_or("", |(parent, _)| parent));
        Some(current)
    })
}

fn joined(directory: &str, name: &str) -> String {
    if directory.is_empty() {
        name.to_owned()
    } else {
        format!("{directory}/{name}")
    }
}

/// The directories whose packages an extraction of `examined` reads: the
/// project's, and those of the files and directories its inputs name.
fn directories(examined: &Revision, definition: &Value) -> BTreeSet<String> {
    fn strings<'a>(value: &'a Value, found: &mut Vec<&'a str>) {
        match value {
            Value::String(text) => found.push(text),
            Value::Array(items) => items.iter().for_each(|item| strings(item, found)),
            Value::Object(fields) => fields.values().for_each(|item| strings(item, found)),
            _ => {}
        }
    }
    let mut directories = BTreeSet::from([crate::project::prefix().trim_end_matches('/').to_owned()]);
    let mut found = Vec::new();
    strings(&definition["inputs"], &mut found);
    for text in found {
        let Ok(path) = crate::project::resolve(text) else {
            continue;
        };
        if path.is_empty() {
            continue;
        }
        if examined.entries.contains_key(&path) {
            directories.insert(path.rsplit_once('/').map_or("", |(parent, _)| parent).to_owned());
        } else {
            let inside = format!("{path}/");
            let index = examined.files.partition_point(|file| file.as_str() < inside.as_str());
            if examined.files.get(index).is_some_and(|file| file.starts_with(&inside)) {
                directories.insert(path);
            }
        }
    }
    directories
}

/// The lockfiles that govern an extraction of `examined`: for each directory
/// it reads, the nearest JavaScript lockfile at or above it.
fn governing(examined: &Revision, definition: &Value) -> Vec<String> {
    let mut lockfiles = BTreeSet::new();
    for directory in directories(examined, definition) {
        let nearest = ancestors(&directory).find_map(|directory| {
            LOCKFILES
                .iter()
                .map(|name| joined(directory, name))
                .find(|path| examined.entries.contains_key(path))
        });
        lockfiles.extend(nearest);
    }
    lockfiles.into_iter().collect()
}

/// A prepare step ID for the install in `directory`, unique among `taken`.
fn step_id(directory: &str, taken: &mut BTreeSet<String>) -> String {
    let base: String = if directory.is_empty() {
        "node-install".into()
    } else {
        let safe: String = directory
            .chars()
            .map(|character| {
                if character.is_ascii_alphanumeric() || "._-".contains(character) {
                    character
                } else {
                    '-'
                }
            })
            .collect();
        format!("node-install-{safe}").chars().take(90).collect()
    };
    let mut id = base.clone();
    let mut number = 2;
    while !taken.insert(id.clone()) {
        id = format!("{base}-{number}");
        number += 1;
    }
    id
}

/// On Windows, package managers are `.cmd` shims a bare name doesn't start.
fn program(argv: &mut [String]) {
    #[cfg(windows)]
    if let Some(path) = super::which(&argv[0]) {
        argv[0] = path.to_string_lossy().into_owned();
    }
    #[cfg(not(windows))]
    let _ = argv;
}

impl Runner {
    /// The install an extraction of `examined` with `definition` needs before
    /// it can read the project's Node packages, given the lockfiles that
    /// differ from the working tree's: none unless its extractor reads them
    /// and a lockfile governing it is among those that differ.
    pub(super) fn node_install(&self, examined: &Revision, definition: &Value, differing: &[String]) -> Option<Install> {
        if !reads_node_packages(definition) {
            return None;
        }
        let lockfiles = governing(examined, definition);
        let changed: Vec<String> = lockfiles.iter().filter(|path| differing.contains(path)).cloned().collect();
        if changed.is_empty() {
            return None;
        }
        let mut taken = BTreeSet::new();
        let prepare = lockfiles
            .iter()
            .map(|lockfile| {
                let directory = lockfile.rsplit_once('/').map_or("", |(parent, _)| parent);
                let berry = examined.entries.contains_key(&joined(directory, ".yarnrc.yml"));
                let mut run = command(lockfile, berry);
                program(&mut run);
                Step {
                    id: step_id(directory, &mut taken),
                    run,
                    key: vec![lockfile.clone()],
                    directory: if directory.is_empty() { ".".into() } else { directory.to_owned() },
                    environment: VARIABLES.iter().map(|name| (*name).to_owned()).collect(),
                    timeout_ms: TIMEOUT_MS,
                }
            })
            .collect();
        Some(Install {
            environment: Environment {
                path: "the runner's install of the commit's Node packages".into(),
                prepare,
                toolchain: Vec::new(),
                strategy: None,
                devcontainer: None,
            },
            differing: changed,
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    #[test]
    fn node_programs_and_typescript_built_ins_read_node_packages() {
        assert!(reads_node_packages(&json!({"extractor": "typescript-public-api"})));
        assert!(reads_node_packages(&json!({"extractor": "nestjs-di"})));
        assert!(!reads_node_packages(&json!({"extractor": "cargo-dependencies"})));
        assert!(reads_node_packages(&json!({"extractor": {"command": ["node", "extract.mjs"]}})));
        assert!(reads_node_packages(
            &json!({"extractor": {"command": ["/usr/local/bin/bun", "extract.ts"]}})
        ));
        assert!(!reads_node_packages(&json!({"extractor": {"command": ["python3", "extract.py"]}})));
    }

    #[test]
    fn step_ids_are_filename_safe_and_unique() {
        let mut taken = BTreeSet::new();
        assert_eq!(step_id("", &mut taken), "node-install");
        assert_eq!(step_id("apps/web site", &mut taken), "node-install-apps-web-site");
        assert_eq!(step_id("apps/web@site", &mut taken), "node-install-apps-web-site-2");
        assert_eq!(ancestors("a/b").collect::<Vec<_>>(), ["a/b", "a", ""]);
        assert_eq!(ancestors("").collect::<Vec<_>>(), [""]);
    }
}
