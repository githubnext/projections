//! `nestjs-di` proposals name the application's bootstrap file when it isn't `src/main.ts`, and say what the extractor
//! needs installed first. The extractor loads TypeScript from the bootstrap file's directory (`src/main.ts`'s by
//! default, else the repository's root), so an application in a workspace package (`server/src/main.ts`) whose
//! TypeScript is installed there, and not at the root, needs `inputs.entry` set to be found at all: until it is, the
//! proposal needs that configuration, and judges what is installed by the application's package, not the root.

use serde_json::{Value, json};

use super::committed::{Committed, EVERY_REVISION, Fit};
use std::path::Path;

pub(super) const EXTRACTOR: &str = "nestjs-di";

/// The oldest `@nestjs/core` with the preview mode and serialized graph the extractor reads.
const MINIMUM_NEST: [u32; 2] = [9, 3];
/// Source files read for a `NestFactory` call at most.
const MOST_READ: usize = 2_000;

/// Whether the project in the repository at `root`, whose `files` hold the detected modules `matched` (pattern, file),
/// lacks NestJS: no `package.json` depends on `@nestjs/core` and no file beside its modules calls `NestFactory`. An
/// Angular application's `@NgModule` classes are `*.module.ts` files too.
pub(super) fn excluded(extractor: &str, root: &Path, files: &[String], matched: &[(&str, &String)]) -> bool {
    if extractor != EXTRACTOR {
        return false;
    }
    let project = crate::project::directory(root);
    let depends = files
        .iter()
        .filter(|file| *file == "package.json" || file.ends_with("/package.json"))
        .any(|manifest| {
            let Ok(text) = std::fs::read_to_string(project.join(manifest)) else {
                return false;
            };
            let Ok(parsed) = serde_json::from_str::<Value>(text.trim_start_matches('\u{feff}')) else {
                return false;
            };
            ["dependencies", "devDependencies", "peerDependencies", "optionalDependencies"]
                .iter()
                .any(|section| parsed[section].get("@nestjs/core").is_some())
        });
    !depends && bootstraps(&project, files, matched).is_empty()
}

/// Prepares the `nestjs-di` `definition` (the extractor `id`) for the project in the repository at `root`, whose
/// files `listing` lists, among them the detected modules `matched` (pattern, file): sets `inputs.entry` to the one file outside
/// `src/main.ts` that calls `NestFactory`, and returns what the proposal needs. The `adopted` definition's own
/// `inputs.module` or `inputs.entry`, when it has one, names the application instead, and its `inputs.snapshot` needs
/// nothing installed. `None` for another extractor.
pub(super) fn prepare(
    definition: &mut Value,
    id: &str,
    root: &Path,
    listing: &super::Listing,
    matched: &[(&str, &String)],
    committed: &Committed,
    adopted: Option<&Value>,
) -> Option<Vec<Value>> {
    if id != EXTRACTOR {
        return None;
    }
    let files = listing.files;
    let inputs = adopted.map(|adopted| &adopted["inputs"]);
    if inputs.is_some_and(|inputs| inputs.get("snapshot").is_some()) {
        return Some(Vec::new());
    }
    let project = crate::project::directory(root);
    let mut needs = Vec::new();
    // The extractor reads the root module's file for `inputs.module`, else the bootstrap file.
    let configured = inputs.and_then(|inputs| {
        inputs["module"]
            .as_str()
            .and_then(|module| module.split('#').next())
            .or_else(|| inputs["entry"].as_str())
            .filter(|file| !file.is_empty())
    });
    let entry = if let Some(configured) = configured {
        Some(configured.to_owned())
    } else if files.iter().any(|file| file == "src/main.ts") {
        Some("src/main.ts".to_owned())
    } else {
        let found = bootstraps(&project, files, matched);
        match found.as_slice() {
            [one] => {
                if !definition["inputs"].is_object() {
                    definition["inputs"] = json!({});
                }
                definition["inputs"]["entry"] = json!(one);
                Some(one.clone())
            }
            [] => {
                needs.push(json!({"kind": "configuration", "message":
                    "no file beside its modules or in their package calls NestFactory: set inputs.entry to the application's main file, or inputs.module to \"<file>#<module class>\""}));
                None
            }
            several => {
                needs.push(json!({"kind": "configuration", "message": format!(
                    "several files call NestFactory ({}): set inputs.entry to the application's main file",
                    several.iter().take(5).cloned().collect::<Vec<_>>().join(", "))}));
                None
            }
        }
    };
    // As the extractor resolves them: TypeScript from the bootstrap file's directory, `@nestjs/core` from the package
    // that holds it. Without a bootstrap file, the configuration need is what to do first, and the packages that then
    // matter are those of the application its modules are in; the repository's root, where an unconfigured run would
    // look, may have no TypeScript that any install puts there.
    let application = entry
        .as_deref()
        .map(|entry| package(files, entry))
        .or_else(|| application(files, matched));
    let start = entry.as_deref().map(directory).or(application).unwrap_or("");
    needs.extend(super::typescript::installed(&project, start, committed));
    if let Some(application) = application {
        needs.extend(core(&project, application, committed));
    }
    Some(needs)
}

/// The directory of `file`, `""` at the root.
fn directory(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(directory, _)| directory)
}

/// The directory of the package that holds `entry`: the nearest with a `package.json` among `files`, else the root.
fn package<'a>(files: &[String], entry: &'a str) -> &'a str {
    let mut package = entry;
    loop {
        package = directory(package);
        if package.is_empty() || files.iter().any(|file| *file == format!("{package}/package.json")) {
            return package;
        }
    }
}

/// The one package that holds every `matched` module, if they are in one.
fn application<'a>(files: &[String], matched: &[(&str, &'a String)]) -> Option<&'a str> {
    let packages: std::collections::BTreeSet<&str> = matched.iter().map(|(_, file)| package(files, file)).collect();
    (packages.len() == 1).then(|| packages.into_iter().next()).flatten()
}

/// The source files that call `NestFactory`, as the extractor finds its bootstrap file: no declarations, tests or
/// `node_modules`. Those in the directories of the `matched` modules or above them, or, when none is, anywhere in the
/// one package that holds the modules (a `workers/` directory beside them), as the extractor searches every file.
fn bootstraps(project: &Path, files: &[String], matched: &[(&str, &String)]) -> Vec<String> {
    let directories: std::collections::BTreeSet<&str> = matched
        .iter()
        .flat_map(|(_, file)| {
            let mut directory = file.rsplit_once('/').map_or("", |(directory, _)| directory);
            let mut found = vec![directory];
            while let Some((parent, _)) = directory.rsplit_once('/') {
                directory = parent;
                found.push(directory);
            }
            // The root too: an application at the top of the repository may bootstrap from `main.ts` there.
            found.push("");
            found
        })
        .collect();
    let beside = calling(project, files, |directory| directories.contains(directory));
    match application(files, matched) {
        Some(package) if beside.is_empty() => calling(project, files, |directory| {
            package.is_empty() || directory == package || directory.starts_with(&format!("{package}/"))
        }),
        _ => beside,
    }
}

/// The source files in the directories `searched` accepts that call `NestFactory`: no declarations, tests or
/// `node_modules`, reading [`MOST_READ`] at most.
fn calling(project: &Path, files: &[String], searched: impl Fn(&str) -> bool) -> Vec<String> {
    files
        .iter()
        .filter(|file| {
            let (directory, name) = file.rsplit_once('/').unwrap_or(("", file));
            searched(directory)
                && !directory.split('/').any(|part| part == "node_modules")
                && [".ts", ".tsx", ".mts", ".cts"].iter().any(|extension| name.ends_with(extension))
                && !name.ends_with(".d.ts")
                && ![".spec.", ".test.", ".e2e-spec."].iter().any(|kind| name.contains(kind))
        })
        .take(MOST_READ)
        .filter(|file| std::fs::read_to_string(project.join(file)).is_ok_and(|text| text.contains("NestFactory.")))
        .cloned()
        .collect()
}

/// Why the application's own `@nestjs/core`, resolved from the package at `directory`, can't run the extractor, in
/// the working tree or in every revision a sweep or comparison reads: each installs its own Node packages from its
/// lockfile, so a version older than the preview mode that the last commit's manifests declare stays a need, with a
/// note that every revision needs the install, even when the working tree has a newer one.
fn core(project: &Path, directory: &str, committed: &Committed) -> Option<Value> {
    let older = |(major, minor): (u32, u32)| major < MINIMUM_NEST[0] || (major == MINIMUM_NEST[0] && minor < MINIMUM_NEST[1]);
    let here = core_here(project, directory, older);
    let minimum = [u64::from(MINIMUM_NEST[0]), u64::from(MINIMUM_NEST[1]), 0];
    let Some(install) = committed.install(directory, "@nestjs/core") else {
        return here;
    };
    let only_here = |what: &str| match &here {
        None => format!("{what} only in this working tree: {EVERY_REVISION}"),
        Some(_) => EVERY_REVISION.to_owned(),
    };
    if !install.installed() {
        return Some(json!({"kind": "install", "message": format!(
            "the application's own @nestjs/core isn't in {}: add it ({})",
            install.source, only_here("installed"))}));
    }
    if install.package != "@nestjs/core" || install.fit(minimum, [u64::MAX; 3]) != Some(Fit::Below) {
        return here;
    }
    Some(json!({"kind": "install", "message": format!(
        "the application's @nestjs/core is {} in {}, older than {}.{}, which has the preview mode the extractor reads: upgrade it ({})",
        install.written, install.source, MINIMUM_NEST[0], MINIMUM_NEST[1], only_here("upgraded"))}))
}

/// Why the `@nestjs/core` installed for `directory` in the working tree can't run the extractor: none is installed, or
/// it is `older` than the preview mode.
fn core_here(project: &Path, directory: &str, older: impl Fn((u32, u32)) -> bool) -> Option<Value> {
    let Some(manifest) = super::typescript::package(project, directory, "@nestjs/core") else {
        return Some(json!({"kind": "install", "message": format!(
            "the application's own @nestjs/core isn't installed: run {}",
            super::typescript::install_command(project, directory))}));
    };
    let version: Vec<u32> = manifest["version"]
        .as_str()?
        .split(['.', '-'])
        .take(2)
        .map_while(|part| part.parse().ok())
        .collect();
    let (major, minor) = (*version.first()?, version.get(1).copied().unwrap_or(0));
    older((major, minor)).then(|| {
        json!({"kind": "install", "message": format!(
            "the application's @nestjs/core is {}, older than {}.{}, which has the preview mode the extractor reads: upgrade it",
            manifest["version"].as_str().unwrap_or_default(), MINIMUM_NEST[0], MINIMUM_NEST[1])})
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A listing of `files`, as explore lists them.
    fn listing(files: &[String]) -> crate::explore::Listing<'_> {
        crate::explore::Listing {
            files,
            subjects: files,
            every: files,
        }
    }

    #[test]
    fn only_a_project_that_uses_nest_is_proposed() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        // An Angular client's `@NgModule`s.
        write("client/package.json", r#"{"dependencies": {"@angular/core": "^20.0.0"}}"#);
        write(
            "client/src/app/app.module.ts",
            "import {NgModule} from '@angular/core'\n@NgModule({})\nexport class AppModule {}\n",
        );
        let mut files: Vec<String> = ["client/package.json", "client/src/app/app.module.ts"].map(str::to_owned).into();
        let module = files[1].clone();
        let matched = vec![("**/*.module.ts", &module)];
        assert!(excluded(EXTRACTOR, root.path(), &files, &matched));
        assert!(!excluded("typescript-public-api", root.path(), &files, &matched));
        // A package that depends on Nest proposes it, as does a bootstrap file without one (a vendored install).
        write("server/package.json", r#"{"devDependencies": {"@nestjs/core": "^11.0.0"}}"#);
        files.push("server/package.json".to_owned());
        assert!(!excluded(EXTRACTOR, root.path(), &files, &matched));
        files.pop();
        write("client/src/main.ts", "NestFactory.create(AppModule)\n");
        files.push("client/src/main.ts".to_owned());
        assert!(!excluded(EXTRACTOR, root.path(), &files, &matched));
    }

    #[test]
    fn an_application_in_a_workspace_package_is_found_with_its_own_typescript() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        write("package.json", r#"{"name": "repo", "private": true}"#);
        write("pnpm-lock.yaml", "");
        write("server/package.json", r#"{"name": "server"}"#);
        write(
            "server/src/main.ts",
            "import {NestFactory} from '@nestjs/core'\nimport {AppModule} from './app.module'\nNestFactory.create(AppModule)\n",
        );
        write("server/src/app.module.ts", "export class AppModule {}");
        write("server/src/users/users.module.ts", "export class UsersModule {}");
        write("server/src/main.spec.ts", "NestFactory.create(AppModule)");
        let files: Vec<String> = [
            "package.json",
            "server/package.json",
            "server/src/main.ts",
            "server/src/main.spec.ts",
            "server/src/app.module.ts",
            "server/src/users/users.module.ts",
        ]
        .map(str::to_owned)
        .into();
        let matched: Vec<(&str, &String)> = vec![("**/*.module.ts", &files[4]), ("**/*.module.ts", &files[5])];
        let mut definition = json!({"id": EXTRACTOR, "extractor": EXTRACTOR, "renderer": "dependency-injection"});
        // Nothing is installed: the proposal needs TypeScript and NestJS, each from the server package.
        let needs = prepare(
            &mut definition,
            EXTRACTOR,
            root.path(),
            &listing(&files),
            &matched,
            &Committed::working_tree(root.path()),
            None,
        )
        .unwrap();
        assert_eq!(definition["inputs"]["entry"], "server/src/main.ts");
        let messages: Vec<&str> = needs.iter().map(|need| need["message"].as_str().unwrap()).collect();
        assert_eq!(
            messages,
            [
                "the repository's own TypeScript isn't installed: run pnpm install",
                "the application's own @nestjs/core isn't installed: run pnpm install"
            ]
        );
        // TypeScript and NestJS installed in the workspace package, not at the root, are found there.
        write(
            "server/node_modules/typescript/package.json",
            r#"{"name": "typescript", "version": "5.9.3"}"#,
        );
        write(
            "server/node_modules/@nestjs/core/package.json",
            r#"{"name": "@nestjs/core", "version": "10.4.0"}"#,
        );
        let mut definition = json!({"id": EXTRACTOR, "extractor": EXTRACTOR, "renderer": "dependency-injection"});
        assert_eq!(
            prepare(
                &mut definition,
                EXTRACTOR,
                root.path(),
                &listing(&files),
                &matched,
                &Committed::working_tree(root.path()),
                None
            )
            .unwrap(),
            Vec::<Value>::new()
        );
        // Upgraded only in the working tree, it is still too old at every revision that installs what the last commit
        // declares.
        let commit = tempfile::tempdir().unwrap();
        std::fs::create_dir_all(commit.path().join("server")).unwrap();
        std::fs::write(
            commit.path().join("server/package.json"),
            r#"{"dependencies": {"@nestjs/core": "^8.4.7", "typescript": "^5.9.3"}}"#,
        )
        .unwrap();
        let needs = prepare(
            &mut definition,
            EXTRACTOR,
            root.path(),
            &listing(&files),
            &matched,
            &Committed::working_tree(commit.path()),
            None,
        )
        .unwrap();
        assert_eq!(
            needs,
            [json!({"kind": "install", "message": format!(
                "the application's @nestjs/core is ^8.4.7 in server/package.json, older than 9.3, which has the preview mode the extractor reads: upgrade it (upgraded only in this working tree: {})",
                super::super::committed::EVERY_REVISION)})]
        );
        // Installed only in the working tree, while the last commit's lockfile has none, every revision lacks it.
        std::fs::write(
            commit.path().join("server/pnpm-lock.yaml"),
            "lockfileVersion: '9.0'\nimporters:\n  .:\n    dependencies: {}\n",
        )
        .unwrap();
        let needs = prepare(
            &mut definition,
            EXTRACTOR,
            root.path(),
            &listing(&files),
            &matched,
            &Committed::working_tree(commit.path()),
            None,
        )
        .unwrap();
        let messages: Vec<&str> = needs.iter().map(|need| need["message"].as_str().unwrap()).collect();
        assert!(
            messages.iter().any(|message| message.starts_with(
                "the application's own @nestjs/core isn't in server/pnpm-lock.yaml: add it (installed only in this working tree: "
            )),
            "{messages:?}"
        );
        // A NestJS too old for preview mode is a need.
        write(
            "server/node_modules/@nestjs/core/package.json",
            r#"{"name": "@nestjs/core", "version": "8.4.7"}"#,
        );
        let needs = prepare(
            &mut definition,
            EXTRACTOR,
            root.path(),
            &listing(&files),
            &matched,
            &Committed::working_tree(root.path()),
            None,
        )
        .unwrap();
        assert!(needs[0]["message"].as_str().unwrap().contains("older than 9.3"), "{needs:?}");
        // Two bootstrap files need configuration.
        write("server/src/worker.ts", "NestFactory.createMicroservice(AppModule)");
        let files: Vec<String> = files.iter().cloned().chain(["server/src/worker.ts".to_owned()]).collect();
        let matched: Vec<(&str, &String)> = vec![("**/*.module.ts", &files[4])];
        let mut definition = json!({"id": EXTRACTOR, "extractor": EXTRACTOR, "renderer": "dependency-injection"});
        let needs = prepare(
            &mut definition,
            EXTRACTOR,
            root.path(),
            &listing(&files),
            &matched,
            &Committed::working_tree(root.path()),
            None,
        )
        .unwrap();
        assert!(definition["inputs"].get("entry").is_none());
        assert_eq!(needs[0]["kind"], "configuration");
        assert!(
            needs[0]["message"]
                .as_str()
                .unwrap()
                .contains("server/src/main.ts, server/src/worker.ts"),
            "{needs:?}"
        );
        assert!(
            prepare(
                &mut definition,
                "spring-di",
                root.path(),
                &listing(&files),
                &matched,
                &Committed::working_tree(root.path()),
                None
            )
            .is_none()
        );
        // A bootstrap file at the root is found from a module below it.
        write("main.ts", "NestFactory.create(AppModule)");
        let files: Vec<String> = ["main.ts".to_owned(), "app/app.module.ts".to_owned()].into();
        let matched: Vec<(&str, &String)> = vec![("**/*.module.ts", &files[1])];
        let mut definition = json!({"id": EXTRACTOR, "extractor": EXTRACTOR, "renderer": "dependency-injection"});
        prepare(
            &mut definition,
            EXTRACTOR,
            root.path(),
            &listing(&files),
            &matched,
            &Committed::working_tree(root.path()),
            None,
        )
        .unwrap();
        assert_eq!(definition["inputs"]["entry"], "main.ts");
    }

    #[test]
    fn an_application_whose_bootstrap_files_are_beside_its_modules_is_judged_by_its_package() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            std::fs::create_dir_all(path.parent().unwrap()).unwrap();
            std::fs::write(path, text).unwrap();
        };
        // A workspace whose server runs as native ES modules, bootstraps from a directory beside its modules, and has
        // TypeScript and NestJS installed only in its own package.
        write("package.json", r#"{"name": "repo", "private": true}"#);
        write("pnpm-lock.yaml", "");
        write("server/package.json", r#"{"name": "server", "type": "module"}"#);
        write(
            "server/node_modules/typescript/package.json",
            r#"{"name": "typescript", "version": "6.0.2"}"#,
        );
        write(
            "server/node_modules/@nestjs/core/package.json",
            r#"{"name": "@nestjs/core", "version": "12.0.0"}"#,
        );
        write("server/src/workers/api.ts", "await NestFactory.create(ApiModule)");
        write(
            "server/src/workers/microservices.ts",
            "await NestFactory.createApplicationContext(AppModule)",
        );
        let files: Vec<String> = [
            "package.json",
            "server/package.json",
            "server/src/app.module.ts",
            "server/src/workers/api.ts",
            "server/src/workers/microservices.ts",
        ]
        .map(str::to_owned)
        .into();
        let matched: Vec<(&str, &String)> = vec![("**/*.module.ts", &files[2])];
        let template = json!({"id": EXTRACTOR, "extractor": EXTRACTOR, "renderer": "dependency-injection"});
        let committed = Committed::working_tree(root.path());
        let mut definition = template.clone();
        let needs = prepare(
            &mut definition,
            EXTRACTOR,
            root.path(),
            &listing(&files),
            &matched,
            &committed,
            None,
        )
        .unwrap();
        // Only the configuration: no TypeScript install at the root, which none would put there, and nothing about ES
        // modules, which load as they run.
        assert_eq!(
            needs,
            [json!({"kind": "configuration", "message":
                "several files call NestFactory (server/src/workers/api.ts, server/src/workers/microservices.ts): set inputs.entry to the application's main file"})]
        );
        // Adopted with its entry, it needs nothing.
        let adopted = json!({"id": EXTRACTOR, "extractor": EXTRACTOR, "inputs": {"entry": "server/src/workers/api.ts"}});
        let needs = prepare(
            &mut template.clone(),
            EXTRACTOR,
            root.path(),
            &listing(&files),
            &matched,
            &committed,
            Some(&adopted),
        );
        assert_eq!(needs.unwrap(), Vec::<Value>::new());
        // What its package lacks is a need, wherever the configuration points.
        std::fs::remove_dir_all(root.path().join("server/node_modules/typescript")).unwrap();
        let needs = prepare(
            &mut template.clone(),
            EXTRACTOR,
            root.path(),
            &listing(&files),
            &matched,
            &committed,
            None,
        )
        .unwrap();
        assert_eq!(needs.len(), 2, "{needs:?}");
        assert_eq!(
            needs[1]["message"],
            "the repository's own TypeScript isn't installed: run pnpm install"
        );
        let module = json!({"id": EXTRACTOR, "extractor": EXTRACTOR, "inputs": {"module": "server/src/app.module.ts#AppModule"}});
        let needs = prepare(
            &mut template.clone(),
            EXTRACTOR,
            root.path(),
            &listing(&files),
            &matched,
            &committed,
            Some(&module),
        )
        .unwrap();
        assert_eq!(needs.len(), 1, "{needs:?}");
        // A snapshot runs nothing.
        let snapshot = json!({"id": EXTRACTOR, "extractor": EXTRACTOR, "inputs": {"snapshot": "nestjs.json"}});
        let needs = prepare(
            &mut template.clone(),
            EXTRACTOR,
            root.path(),
            &listing(&files),
            &matched,
            &committed,
            Some(&snapshot),
        );
        assert_eq!(needs.unwrap(), Vec::<Value>::new());
    }
}
