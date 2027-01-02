//! Whether the programs a built-in extractor runs (`terraform`, `helm`, the project's `node`) are installed: an
//! extraction that can't start one fails, and Projections never installs them. A program is looked for as the
//! extractor starts it: by its exact name on `PATH`, or as a path from where it runs, and only an executable counts.

use crate::extractors::Program;
use serde_json::Value;
use std::path::Path;

/// What `definition`'s built-in extractor runs that isn't installed, once each, with how to install it: a program its
/// project at `project`, in the checkout at `root`, doesn't have on `PATH`, or under the directory its granted home variable names. `variable`
/// reads this process's environment.
pub(crate) fn missing(root: &Path, project: &Path, definition: &Value, variable: impl Fn(&str) -> Option<String> + Copy) -> Vec<String> {
    // Found as the extractor's own run finds it: every command's but `projections pr`'s runs projections' code, so it
    // searches as a trusted run does.
    missing_as(root, project, definition, variable, crate::runtime::TRUSTED)
}

/// [`missing`], each program looked for as a `trusted` run finds it, or as a run without trust (`projections pr`'s)
/// does.
fn missing_as(
    root: &Path,
    project: &Path,
    definition: &Value,
    variable: impl Fn(&str) -> Option<String> + Copy,
    trusted: bool,
) -> Vec<String> {
    let extractor = crate::extractors::builtin(definition).unwrap_or_default();
    let mut seen = std::collections::BTreeSet::new();
    crate::extractors::programs(definition)
        .into_iter()
        .filter(|program| seen.insert(program.program.clone()))
        // aspire-app-model's `dotnet` is the first outside the checkout, which its runtime check finds and reports.
        .filter(|program| !(program.program == "dotnet" && super::dotnet::checks_its_own_dotnet(extractor)))
        // jpa-schema's `java` is the first outside the checkout, which its Java check finds and reports, where it starts it.
        .filter(|program| !(program.program == "java" && super::java::checks_its_own_java(extractor)))
        // The Ruby built-ins' `ruby` is the first outside the checkout, at least Ruby 3.3, which the Ruby check finds.
        .filter(|program| !super::ruby::checks_its_own_ruby(extractor, &program.program))
        .filter_map(|program| {
            unmet(
                root,
                project,
                extractor,
                &program,
                trusted && !outside_checkout(extractor, &program),
                super::toolchains::granted(definition, variable),
            )
        })
        .collect()
}

/// Whether `extractor` always starts `program` as the first outside the checkout, even when trusted: swift-public-api's
/// machine `swift`, which builds and runs its program, never the repository's (one entry when it dumps with `swift` too).
fn outside_checkout(extractor: &str, program: &Program) -> bool {
    extractor == "swift-public-api" && program.program == "swift"
}

/// Why `program` can't run for `extractor`, if it can't: looked for as a `trusted` run, or a run without trust, finds it.
fn unmet(
    root: &Path,
    project: &Path,
    extractor: &str,
    program: &Program,
    trusted: bool,
    variable: impl Fn(&str) -> Option<String>,
) -> Option<String> {
    let name = &program.program;
    let instead = program
        .input
        .map(|input| format!(", or set inputs.{input} to the one to run"))
        .unwrap_or_default();
    let fix = format!("{}{instead}. Projections never installs it", program.install);
    if let Some((home, directory)) = program.home.and_then(|home| Some((home, variable(home)?))) {
        let path = Path::new(&directory)
            .join("bin")
            .join(format!("{name}{}", std::env::consts::EXE_SUFFIX));
        return (!super::lookup::executable(&path)).then(|| {
            format!(
                "{extractor} runs {name} from {home}, but {} isn't an executable there: {fix}",
                path.display()
            )
        });
    }
    // The extractor starts exactly this name (a bare `python3` isn't swapped for `python`), from where it runs.
    let directory = program
        .directory
        .as_deref()
        .map_or_else(|| project.to_owned(), |directory| project.join(directory));
    // Why a run without trust refuses a path the extractor would start, the first one it refuses.
    let mut refused = None;
    let found = std::iter::once(name).chain(&program.alternatives).any(|candidate| {
        if trusted {
            super::lookup::find_trusted(&directory, candidate).is_some_and(|found| super::lookup::executable(&found))
        } else {
            super::lookup::find_executable(&directory, root, candidate)
                .map_err(|reason| refused = refused.take().or(reason))
                .is_ok()
        }
    });
    if !found && let Some(reason) = refused {
        return Some(format!("{reason}, and {extractor} runs it: {fix}"));
    }
    (!found).then(|| {
        let place = if projections_extractor_sdk::programs::runs_as_written(name, cfg!(windows)) {
            let shown = directory
                .strip_prefix(project)
                .ok()
                .filter(|relative| !relative.as_os_str().is_empty())
                .map_or_else(|| "the project".to_owned(), |relative| relative.display().to_string());
            format!("an executable in {shown}")
        } else {
            "on PATH".to_owned()
        };
        if program.alternatives.is_empty() {
            return format!("{name} isn't {place}, and {extractor} runs it: {fix}");
        }
        let names = std::iter::once(name.as_str())
            .chain(program.alternatives.iter().map(String::as_str))
            .collect::<Vec<_>>()
            .join(", ");
        format!("None of {names} is {place}, and {extractor} runs the first there is: {fix}")
    })
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    #[test]
    fn a_program_an_extractor_runs_is_missing_until_it_is_installed() {
        let project = tempfile::tempdir().unwrap();
        let none = |_: &str| None;
        let path = "programs-test-no-such-terraform";
        let named = json!({"extractor": "terraform-infrastructure", "inputs": {"directory": "infra", "terraformPath": path}});
        let found = super::missing(project.path(), project.path(), &named, none);
        assert_eq!(found.len(), 1, "{found:?}");
        assert!(
            found[0].starts_with(&format!(
                "{path} isn't on PATH, and terraform-infrastructure runs it: install Terraform"
            )),
            "{found:?}"
        );
        assert!(found[0].contains("or set inputs.terraformPath to the one to run"), "{found:?}");
        // A pre-exported plan runs no Terraform, nor does an extractor that runs nothing.
        let exported = json!({"extractor": "terraform-infrastructure", "inputs": {"planJsonPath": "plan.json"}});
        assert!(super::missing(project.path(), project.path(), &exported, none).is_empty());
        assert!(super::missing(project.path(), project.path(), &json!({"extractor": "repository-map"}), none).is_empty());
        // One in the project is found there, once it may run.
        let local = json!({"extractor": "terraform-infrastructure", "inputs": {"terraformPath": "./tf"}});
        std::fs::write(project.path().join("tf"), "").unwrap();
        #[cfg(unix)]
        assert!(super::missing(project.path(), project.path(), &local, none)[0].starts_with("./tf isn't an executable in the project"));
        executable(&project.path().join("tf"));
        assert!(super::missing(project.path(), project.path(), &local, none).is_empty());

        // A relative program is found from where the extractor runs it.
        std::fs::create_dir_all(project.path().join("app")).unwrap();
        let indexer =
            |root: &str| json!({"extractor": "scip-file-references", "inputs": {"root": root, "indexer": ["./indexer", "index"]}});
        std::fs::write(project.path().join("app").join("indexer"), "").unwrap();
        executable(&project.path().join("app").join("indexer"));
        assert!(super::missing(project.path(), project.path(), &indexer("app"), none).is_empty());
        let found = super::missing(project.path(), project.path(), &indexer("."), none);
        assert!(found[0].starts_with("./indexer isn't an executable in the project"), "{found:?}");

        // Each tool a definition renders its policies with, once each, and its nested input; none for rendered manifests.
        let both = json!({"extractor": "tetragon-policies", "inputs": {
            "helm": {"chart": "c", "helmPath": "no-such-helm"},
            "kustomize": {"path": "k", "kustomizePath": "no-such-kustomize"}}});
        let found = super::missing(project.path(), project.path(), &both, none);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found[0].contains("install Helm") && found[1].contains("install kustomize"),
            "{found:?}"
        );
        assert!(found[0].contains("or set inputs.helm.helmPath to the one to run"), "{found:?}");
        let mut rendered = both.clone();
        rendered["inputs"]["renderedManifestsPath"] = json!("out.yaml");
        assert!(super::missing(project.path(), project.path(), &rendered, none).is_empty());

        // A prebuilt Go helper runs instead of go, and a command-output command its own program.
        let helper = json!({"extractor": "go-public-api", "inputs": {"goHelperPath": "./no-such-helper"}});
        let found = super::missing(project.path(), project.path(), &helper, none);
        assert!(
            found[0].starts_with("./no-such-helper isn't an executable in the project, and go-public-api runs it"),
            "{found:?}"
        );
        let commands =
            json!({"extractor": "command-output", "inputs": {"commands": [{"id": "a", "label": "A", "command": ["no-such-tool", "x"]}]}});
        assert!(super::missing(project.path(), project.path(), &commands, none)[0].starts_with("no-such-tool isn't on PATH"));

        // A JDK the definition grants JAVA_HOME for is looked for there.
        let home = tempfile::tempdir().unwrap();
        let java_home = home.path().display().to_string();
        let spring = json!({"extractor": "spring-di", "execution": {"environment": ["JAVA_HOME"]}});
        let variable = |name: &str| (name == "JAVA_HOME").then(|| java_home.clone());
        let found = super::missing(project.path(), project.path(), &spring, variable);
        assert!(found[0].starts_with("spring-di runs javac from JAVA_HOME, but "), "{found:?}");
        assert!(found[0].contains("isn't an executable there"), "{found:?}");
        std::fs::create_dir_all(home.path().join("bin")).unwrap();
        let javac = home.path().join("bin").join(format!("javac{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&javac, "").unwrap();
        executable(&javac);
        assert!(super::missing(project.path(), project.path(), &spring, variable).is_empty());
    }

    #[test]
    fn a_program_named_by_a_path_inside_the_repository_is_found_as_a_trusted_run_finds_it() {
        let project = tempfile::tempdir().unwrap();
        let venv = project.path().join(".venv").join("bin");
        std::fs::create_dir_all(&venv).unwrap();
        std::fs::write(venv.join("python"), "").unwrap();
        executable(&venv.join("python"));
        let definition = json!({"extractor": "python-public-api", "inputs": {"python": "./.venv/bin/python"}});
        let found = super::missing(project.path(), project.path(), &definition, |_: &str| None);
        assert!(!found.iter().any(|found| found.starts_with("./.venv/bin/python")), "{found:?}");
    }

    #[test]
    fn without_trust_a_program_named_by_a_path_inside_the_repository_is_missing_saying_why() {
        let (project, machine) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let none = |_: &str| None;
        let venv = project.path().join(".venv").join("bin");
        std::fs::create_dir_all(&venv).unwrap();
        let planted = venv.join("python");
        let installed = machine.path().join("python");
        for file in [&planted, &installed] {
            std::fs::write(file, "").unwrap();
            executable(file);
        }
        // Without trust (as `projections pr` runs), one in the repository, however it's named, isn't run.
        let named = |python: &str| {
            let definition = json!({"extractor": "python-public-api", "inputs": {"python": python}});
            super::missing_as(project.path(), project.path(), &definition, none, false)
                .into_iter()
                .filter(|found| found.starts_with(python))
                .collect::<Vec<_>>()
        };
        for python in [planted.to_string_lossy().into_owned(), "./.venv/bin/python".to_owned()] {
            let found = named(&python);
            assert_eq!(found.len(), 1, "{python}: {found:?}");
            assert!(
                found[0].starts_with(&format!(
                    "{python} is inside the examined repository or the directory it runs in, where a program never runs from without --trust, and python-public-api runs it: "
                )),
                "{found:?}"
            );
        }
        // One outside it is found.
        assert!(named(&installed.to_string_lossy()).is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn without_trust_doctor_looks_for_the_file_the_system_opens_for_a_path_through_a_link() {
        let (project, machine) = (tempfile::tempdir().unwrap(), tempfile::tempdir().unwrap());
        let tools = machine.path().canonicalize().unwrap();
        // `link` leads to `versions/bin`: `link/../python` is `versions/python`, and no `python` is beside `link`.
        std::fs::create_dir_all(tools.join("versions").join("bin")).unwrap();
        let python = tools.join("versions").join("python");
        std::fs::write(&python, "").unwrap();
        executable(&python);
        std::os::unix::fs::symlink(tools.join("versions").join("bin"), tools.join("link")).unwrap();
        let missing = |named: &str| {
            let definition = json!({"extractor": "python-public-api", "inputs": {"python": named}});
            super::missing_as(project.path(), project.path(), &definition, |_: &str| None, false)
                .into_iter()
                .filter(|found| found.starts_with(named))
                .collect::<Vec<_>>()
        };
        let through = tools.join("link").join("..").join("python").to_string_lossy().into_owned();
        assert!(missing(&through).is_empty(), "{:?}", missing(&through));
        // One that opens a file in the project is missing, saying so.
        let inside = project.path().canonicalize().unwrap();
        std::fs::create_dir_all(inside.join("bin").join("sub")).unwrap();
        std::fs::write(inside.join("bin").join("python"), "").unwrap();
        executable(&inside.join("bin").join("python"));
        std::os::unix::fs::symlink(inside.join("bin").join("sub"), tools.join("into")).unwrap();
        std::fs::write(tools.join("python"), "").unwrap();
        executable(&tools.join("python"));
        let into = tools.join("into").join("..").join("python").to_string_lossy().into_owned();
        let found = missing(&into);
        assert!(
            found.len() == 1 && found[0].contains("is inside the examined repository"),
            "{found:?}"
        );
    }

    #[cfg(windows)]
    #[test]
    fn without_trust_a_program_named_from_a_drive_without_its_root_is_missing_saying_why() {
        let project = tempfile::tempdir().unwrap();
        let python = r"C:dir\python.exe";
        let definition = json!({"extractor": "python-public-api", "inputs": {"python": python}});
        let found = super::missing_as(project.path(), project.path(), &definition, |_: &str| None, false);
        assert!(
            found
                .iter()
                .any(|found| found.starts_with(&format!("{python} names a drive without its root"))),
            "{found:?}"
        );
    }

    /// Lets `path` run.
    fn executable(path: &std::path::Path) {
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(path, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
        #[cfg(not(unix))]
        let _ = path;
    }

    #[test]
    fn swift_public_apis_machine_swift_is_looked_for_outside_the_checkout_even_under_trust() {
        use projections_extractor_sdk::Program;
        let programs = |inputs| crate::extractors::programs(&json!({"extractor": "swift-public-api", "inputs": inputs}));
        let swift = Program::fixed("swift", "");
        assert!(super::outside_checkout("swift-public-api", &swift));
        // The repository's own `project-swift` dumps, found as a trusted run finds it; the machine's
        // `swift` beside it is still looked for outside the checkout.
        let named = programs(json!({"swiftPath": "project-swift"}));
        let outside: Vec<_> = named
            .iter()
            .map(|program| super::outside_checkout("swift-public-api", program))
            .collect();
        assert_eq!(outside, [false, true], "{named:?}");
        assert!(!super::outside_checkout("command-output", &swift));
    }

    #[test]
    fn a_program_with_alternatives_is_missing_only_when_none_of_them_is_installed() {
        let project = tempfile::tempdir().unwrap();
        let none = |_: &str| None;
        let missing = projections_extractor_sdk::Program::fixed("programs-test-no-such-python", "install Python");
        let found = missing.clone().or(&["git"]);
        assert_eq!(
            super::unmet(project.path(), project.path(), "python-public-api", &found, false, none),
            None
        );
        let unmet = super::unmet(
            project.path(),
            project.path(),
            "python-public-api",
            &missing.or(&["programs-test-no-such-py"]),
            false,
            none,
        )
        .unwrap();
        assert!(
            unmet.starts_with("None of programs-test-no-such-python, programs-test-no-such-py is on PATH"),
            "{unmet}"
        );
    }
}
