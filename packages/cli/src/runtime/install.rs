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

/// JavaScript lockfiles, in the order one is chosen when a directory holds
/// several. npm reads `npm-shrinkwrap.json` in preference to `package-lock.json`.
pub(crate) const LOCKFILES: [&str; 6] = [
    "bun.lock",
    "bun.lockb",
    "pnpm-lock.yaml",
    "yarn.lock",
    "npm-shrinkwrap.json",
    "package-lock.json",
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
    /// Each step's lockfile, in step order.
    lockfiles: Vec<String>,
    /// The `packageManager` each step's `package.json` declares (`yarn@4.5.0`), in step order.
    declared: Vec<Option<String>>,
    pub(super) differing: Vec<String>,
}

impl Install {
    /// The commands it runs, each with its lockfile: `npm ci --ignore-scripts … (package-lock.json)`.
    pub(super) fn commands(&self) -> String {
        self.environment
            .prepare
            .iter()
            .zip(&self.lockfiles)
            .map(|(step, lockfile)| format!("{} ({lockfile})", step.run.join(" ")))
            .collect::<Vec<_>>()
            .join("; ")
    }

    /// Records the last install that ran (its `outcomes` say so) in the leased workspace whose prepare runs `records`
    /// holds, once they all succeeded ([`super::lending::retained`]). Only the last: one that ran after another may
    /// have rewritten what the earlier installed (a root workspace install, a nested package's `node_modules`), as
    /// running any step forgets what was recorded before it.
    pub(super) fn record(
        &self,
        examined: &Revision,
        outcomes: &[Value],
        records: Option<&crate::environment::Records>,
    ) -> anyhow::Result<()> {
        super::lending::retained::installed(records, self.recorded(examined, outcomes).as_slice())
    }

    /// The directory of the last step that ran, with the lockfile and the blob `examined` holds of it.
    fn recorded(&self, examined: &Revision, outcomes: &[Value]) -> Option<super::lending::retained::Install> {
        let ran = |step: &Step| {
            outcomes
                .iter()
                .any(|outcome| outcome["id"] == step.id.as_str() && outcome["status"] == "succeeded")
        };
        let (step, lockfile) = self.environment.prepare.iter().zip(&self.lockfiles).rfind(|(step, _)| ran(step))?;
        let (_, blob) = examined.entries.get(lockfile)?;
        Some(super::lending::retained::Install {
            directory: if step.directory == "." {
                String::new()
            } else {
                step.directory.clone()
            },
            lockfile: lockfile.clone(),
            blob: blob.clone()?,
        })
    }

    /// Whether any step would run: one whose last run in `records` isn't current for its key in `keys`. A workspace
    /// that already holds the commit's install runs none, so it needs no network.
    pub(super) fn due(&self, keys: &std::collections::BTreeMap<String, String>, records: &crate::environment::Records) -> bool {
        let recorded = records.load();
        self.environment
            .prepare
            .iter()
            .any(|step| !crate::environment::current(&recorded["steps"][&step.id], &keys[&step.id]))
    }

    /// The first package manager a step runs that isn't on `path` (the search path installs run with): what is
    /// missing and how to get it, said the same way wherever it is missing.
    /// Only a step that will run needs its package manager: the first due one (whose last run in `records` isn't
    /// current for its key in `keys`) and every step after it, which runs after it.
    pub(super) fn unavailable(
        &self,
        path: Option<&std::ffi::OsStr>,
        keys: &std::collections::BTreeMap<String, String>,
        records: &crate::environment::Records,
    ) -> Option<String> {
        let recorded = records.load();
        let due = |step: &Step| !crate::environment::current(&recorded["steps"][&step.id], &keys[&step.id]);
        self.environment
            .prepare
            .iter()
            .zip(&self.declared)
            .skip_while(|(step, _)| !due(step))
            .find(|(step, _)| path.is_none_or(|path| super::which_in(&step.run[0], path).is_none()))
            .map(|(step, declared)| {
                let program = Path::new(&step.run[0])
                    .file_stem()
                    .and_then(|name| name.to_str())
                    .unwrap_or(&step.run[0]);
                super::install_report::unavailable(program, declared.as_deref())
            })
    }
}

/// Whether `definition`'s extractor reads the project's installed Node
/// packages: a built-in that uses the project's TypeScript, or a custom
/// command that Node or Bun runs.
pub(crate) fn reads_node_packages(definition: &Value) -> bool {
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
pub(super) fn command(lockfile: &str, berry: bool) -> Vec<String> {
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
        let Ok(mut path) = crate::project::resolve(text) else {
            continue;
        };
        // A module named with its class (`nestjs-di`'s `src/app.module.ts#AppModule`).
        if !examined.entries.contains_key(&path)
            && let Some((file, _)) = text.rsplit_once('#')
            && let Ok(file) = crate::project::resolve(file)
            && examined.entries.contains_key(&file)
        {
            path = file;
        }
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
    /// Records that `failure`'s commit couldn't install its own Node packages, for the command to say once.
    pub(super) fn install_failed(&self, failure: super::InstallFailure) {
        self.install_failures
            .lock()
            .unwrap_or_else(|error| error.into_inner())
            .push(failure);
    }

    /// The install an extraction of `examined` with `definition` needs before
    /// it can read the project's Node packages, given the lockfiles that
    /// differ from the working tree's: none unless its extractor reads them
    /// and a lockfile governing it is among those that differ.
    pub(super) fn node_install(&self, examined: &Revision, definition: &Value, differing: &[String]) -> Option<Install> {
        if !reads_node_packages(definition) {
            return None;
        }
        // Only those that concern it ([`super::borrowing`]): a renderer's beside what it reads is Projections' own.
        let reads = super::borrowing::Reads::of(definition);
        let mut lockfiles = governing(examined, definition);
        lockfiles.retain(|lockfile| reads.concerns(lockfile));
        let changed: Vec<String> = lockfiles.iter().filter(|path| differing.contains(path)).cloned().collect();
        if changed.is_empty() {
            return None;
        }
        let mut taken = BTreeSet::new();
        let declared = lockfiles
            .iter()
            .map(|lockfile| self.declared_manager(examined, lockfile.rsplit_once('/').map_or("", |(parent, _)| parent)))
            .collect();
        let prepare = lockfiles
            .iter()
            .map(|lockfile| {
                let directory = lockfile.rsplit_once('/').map_or("", |(parent, _)| parent);
                let berry = lockfile.ends_with("yarn.lock") && self.yarn_berry(examined, directory, lockfile);
                let mut run = command(lockfile, berry);
                program(&mut run);
                Step {
                    id: step_id(directory, &mut taken),
                    run,
                    // Keys are globs; the lockfile's path is literal.
                    key: vec![globset::escape(lockfile)],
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
            lockfiles,
            declared,
            differing: changed,
        })
    }

    /// The `packageManager` the `package.json` in `directory` declares (`yarn@4.5.0`), if any.
    fn declared_manager(&self, examined: &Revision, directory: &str) -> Option<String> {
        let manifest = joined(directory, "package.json");
        examined
            .entries
            .contains_key(&manifest)
            .then(|| self.read_file(examined, &manifest, 16 * 1024 * 1024).ok())
            .flatten()
            .and_then(|bytes| serde_json::from_slice::<Value>(&bytes).ok())
            .and_then(|manifest| manifest["packageManager"].as_str().map(str::to_owned))
    }

    /// Whether the `yarn.lock` in `directory` is Yarn 2 or later's: by the
    /// lockfile's format, else by the `packageManager` its `package.json`
    /// declares, else by a `.yarnrc.yml` beside it.
    fn yarn_berry(&self, examined: &Revision, directory: &str, lockfile: &str) -> bool {
        if let Ok(bytes) = self.read_file(examined, lockfile, 256 * 1024 * 1024) {
            return String::from_utf8_lossy(&bytes).lines().any(|line| line.starts_with("__metadata:"));
        }
        match self
            .declared_manager(examined, directory)
            .as_deref()
            .and_then(|value| value.strip_prefix("yarn@"))
        {
            Some(version) => !version.starts_with("1."),
            None => examined.entries.contains_key(&joined(directory, ".yarnrc.yml")),
        }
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

    /// A revision of `files` on disk, as a temporary materialization.
    fn revision(files: &[(&str, &str)]) -> Revision {
        let directory = tempfile::tempdir().unwrap();
        for (path, text) in files {
            let file = directory.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, text).unwrap();
        }
        let mut names: Vec<String> = files.iter().map(|(path, _)| (*path).to_owned()).collect();
        names.sort();
        Revision {
            storage: super::super::revision::Storage::Temporary(directory),
            entries: names.iter().map(|path| (path.clone(), ("100644".to_owned(), None))).collect(),
            files: names,
            skipped: Vec::new(),
            unwritable: Default::default(),
            repository: json!({"ref": "test"}),
            tree: None,
            identity: Default::default(),
        }
    }

    fn install(files: &[(&str, &str)], definition: Value, differing: &[&str]) -> Option<Install> {
        let examined = revision(files);
        let differing: Vec<String> = differing.iter().map(|path| (*path).to_owned()).collect();
        Runner::new(std::env::temp_dir(), true).node_install(&examined, &definition, &differing)
    }

    #[test]
    fn npm_shrinkwrap_governs_before_package_lock() {
        let files = [("npm-shrinkwrap.json", "{}"), ("package-lock.json", "{}"), ("index.ts", "")];
        let definition = json!({"extractor": "typescript-public-api"});
        let found = install(&files, definition.clone(), &["npm-shrinkwrap.json"]).unwrap();
        assert_eq!(found.lockfiles, ["npm-shrinkwrap.json"]);
        assert!(install(&files, definition, &["package-lock.json"]).is_none());
    }

    #[test]
    fn a_module_named_with_its_class_is_governed_by_its_own_lockfile() {
        let files = [("apps/api/package-lock.json", "{}"), ("apps/api/src/app.module.ts", "")];
        let definition = json!({"extractor": "nestjs-di", "inputs": {"module": "apps/api/src/app.module.ts#AppModule"}});
        let found = install(&files, definition, &["apps/api/package-lock.json"]).unwrap();
        assert_eq!(found.environment.prepare[0].directory, "apps/api");
    }

    #[test]
    fn yarn_berry_is_told_by_its_lockfile_or_declared_version() {
        let definition = json!({"extractor": "typescript-public-api"});
        // On Windows the program is resolved to its full path; compare its name.
        let run = |files: &[(&str, &str)]| {
            let mut run = install(files, definition.clone(), &["yarn.lock"]).unwrap().environment.prepare[0]
                .run
                .clone();
            run[0] = Path::new(&run[0]).file_stem().unwrap().to_string_lossy().into_owned();
            run.join(" ")
        };
        let berry = "yarn install --immutable --mode=skip-build";
        assert_eq!(run(&[("yarn.lock", "__metadata:\n  version: 8\n")]), berry);
        assert!(run(&[("yarn.lock", "# yarn lockfile v1\n")]).contains("--frozen-lockfile"));
        // An unreadable lockfile (here, a directory) falls back to packageManager.
        let declared = [("yarn.lock/x", ""), ("package.json", r#"{"packageManager":"yarn@4.5.0"}"#)];
        let examined = revision(&declared);
        let runner = Runner::new(std::env::temp_dir(), true);
        assert!(runner.yarn_berry(&examined, "", "yarn.lock"));
    }

    #[test]
    fn a_renderers_lockfile_is_never_installed_beside_the_projects_own() {
        let files = [
            ("package-lock.json", "{}"),
            (".projections/surface/renderer/package-lock.json", "{}"),
            (".projections/surface/renderer/package.json", "{}"),
        ];
        let definition = json!({"extractor": {"command": ["node", "extract.mjs"]},
            "inputs": {"package": ".projections/surface/renderer/package.json"}});
        // The root's differs: only it is installed.
        let found = install(&files, definition.clone(), &["package-lock.json"]).unwrap();
        assert_eq!(found.lockfiles, ["package-lock.json"]);
        assert_eq!(found.environment.prepare.len(), 1);
        // Only the renderer's differs: nothing is.
        assert!(install(&files, definition, &[".projections/surface/renderer/package-lock.json"]).is_none());
    }

    #[test]
    fn a_lockfile_path_with_glob_characters_is_its_own_key() {
        let files = [("apps/web[1]/package-lock.json", "{}"), ("apps/web[1]/index.ts", "")];
        let definition = json!({"extractor": "typescript-public-api", "inputs": {"entrypoints": ["apps/web[1]/index.ts"]}});
        let found = install(&files, definition, &["apps/web[1]/package-lock.json"]).unwrap();
        let listed = ["apps/web[1]/package-lock.json".to_owned(), "apps/web1/package-lock.json".to_owned()];
        assert_eq!(found.environment.prepare[0].matches(&listed).unwrap(), [&listed[0]]);
    }

    #[test]
    #[cfg(unix)]
    fn every_step_from_the_first_due_one_needs_its_package_manager() {
        let step = |id: &str, program: &str| crate::environment::Step {
            id: id.to_owned(),
            run: vec![program.to_owned(), "install".to_owned()],
            key: vec![format!("{id}/lockfile")],
            directory: id.to_owned(),
            environment: Vec::new(),
            timeout_ms: TIMEOUT_MS,
        };
        let install = Install {
            environment: Environment {
                path: ".github/projections/environment.json".to_owned(),
                prepare: vec![step("npm", "npm"), step("yarn", "yarn")],
                toolchain: Vec::new(),
                strategy: None,
                devcontainer: None,
            },
            lockfiles: vec!["npm/package-lock.json".to_owned(), "yarn/yarn.lock".to_owned()],
            declared: vec![None, None],
            differing: Vec::new(),
        };
        let keys = std::collections::BTreeMap::from([("npm".to_owned(), "new".to_owned()), ("yarn".to_owned(), "same".to_owned())]);
        let state = tempfile::tempdir().unwrap();
        std::fs::write(
            state.path().join("prepare.json"),
            json!({"steps": {"npm": {"status": "succeeded", "key": "old"}, "yarn": {"status": "succeeded", "key": "same"}}}).to_string(),
        )
        .unwrap();
        let records = crate::environment::Records::new(state.path().to_path_buf());
        let bin = tempfile::tempdir().unwrap();
        std::fs::write(bin.path().join("npm"), "").unwrap();
        // `yarn` is current, but runs after `npm`, which is due: it needs yarn, which isn't there.
        let missing = install.unavailable(Some(bin.path().as_os_str()), &keys, &records).unwrap();
        assert!(missing.contains("yarn"), "{missing}");
        std::fs::write(bin.path().join("yarn"), "").unwrap();
        assert_eq!(install.unavailable(Some(bin.path().as_os_str()), &keys, &records), None);
    }

    /// A root workspace install that runs after a nested one may rewrite the nested `node_modules`: only the last
    /// install that ran is recorded.
    #[test]
    fn only_the_last_install_that_ran_is_recorded() {
        let files = [
            ("package-lock.json", "{}"),
            ("apps/web/package-lock.json", "{}"),
            ("apps/web/index.ts", ""),
        ];
        let definition = json!({"extractor": "typescript-public-api", "inputs": {"entrypoints": ["apps/web/index.ts"]}});
        let mut examined = revision(&files);
        for (path, _) in files {
            examined
                .entries
                .insert(path.to_owned(), ("100644".to_owned(), Some(format!("blob {path}"))));
        }
        let differing = ["package-lock.json".to_owned(), "apps/web/package-lock.json".to_owned()];
        let found = Runner::new(std::env::temp_dir(), true)
            .node_install(&examined, &definition, &differing)
            .unwrap();
        let outcome = |step: &Step, status: &str| json!({"id": step.id, "status": status});
        let [nested, root] = [&found.environment.prepare[0], &found.environment.prepare[1]];
        assert_eq!((nested.directory.as_str(), root.directory.as_str()), ("apps/web", "."));
        let recorded = found
            .recorded(&examined, &[outcome(nested, "succeeded"), outcome(root, "succeeded")])
            .unwrap();
        assert_eq!(
            (recorded.directory.as_str(), recorded.blob.as_str()),
            ("", "blob package-lock.json")
        );
        let recorded = found
            .recorded(&examined, &[outcome(nested, "succeeded"), outcome(root, "current")])
            .unwrap();
        assert_eq!(recorded.directory, "apps/web");
        assert!(
            found
                .recorded(&examined, &[outcome(nested, "current"), outcome(root, "current")])
                .is_none()
        );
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
