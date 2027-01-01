//! Whether the programs a built-in extractor runs (`terraform`, `helm`, the project's `node`) are installed: an
//! extraction that can't start one fails, and Projections never installs them. A program is looked for as the
//! extractor starts it: by its exact name on `PATH`, or as a path from where it runs, and only an executable counts.

use crate::extractors::Program;
use serde_json::Value;
use std::path::Path;

/// What `definition`'s built-in extractor runs that isn't installed, once each, with how to install it: a program its
/// project at `project` doesn't have on `PATH`, or under the directory its granted home variable names. `variable` reads
/// this process's environment.
pub(crate) fn missing(project: &Path, definition: &Value, variable: impl Fn(&str) -> Option<String> + Copy) -> Vec<String> {
    let extractor = crate::extractors::builtin(definition).unwrap_or_default();
    let mut seen = std::collections::BTreeSet::new();
    crate::extractors::programs(definition)
        .into_iter()
        .filter(|program| seen.insert(program.program.clone()))
        // aspire-app-model's `dotnet` is the one its runtime check finds and reports.
        .filter(|program| !(program.program == "dotnet" && super::dotnet::checks_its_own_dotnet(extractor)))
        // jpa-schema's `java` is the one its Java check finds and reports, where it starts it.
        .filter(|program| !(program.program == "java" && super::java::checks_its_own_java(extractor)))
        // The Ruby built-ins' `ruby` is at least Ruby 3.3, which the Ruby check finds.
        .filter(|program| !super::ruby::checks_its_own_ruby(extractor, &program.program))
        .filter_map(|program| unmet(project, extractor, &program, super::toolchains::granted(definition, variable)))
        .collect()
}

/// Why `program` can't run for `extractor`, if it can't: looked for as its run finds it.
fn unmet(project: &Path, extractor: &str, program: &Program, variable: impl Fn(&str) -> Option<String>) -> Option<String> {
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
    let found = std::iter::once(name)
        .chain(&program.alternatives)
        .any(|candidate| super::lookup::find(&directory, candidate).is_some_and(|found| super::lookup::executable(&found)));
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
        let found = super::missing(project.path(), &named, none);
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
        assert!(super::missing(project.path(), &exported, none).is_empty());
        assert!(super::missing(project.path(), &json!({"extractor": "repository-map"}), none).is_empty());
        // One in the project is found there, once it may run.
        let local = json!({"extractor": "terraform-infrastructure", "inputs": {"terraformPath": "./tf"}});
        std::fs::write(project.path().join("tf"), "").unwrap();
        #[cfg(unix)]
        assert!(super::missing(project.path(), &local, none)[0].starts_with("./tf isn't an executable in the project"));
        executable(&project.path().join("tf"));
        assert!(super::missing(project.path(), &local, none).is_empty());

        // A relative program is found from where the extractor runs it.
        std::fs::create_dir_all(project.path().join("app")).unwrap();
        let indexer =
            |root: &str| json!({"extractor": "scip-file-references", "inputs": {"root": root, "indexer": ["./indexer", "index"]}});
        std::fs::write(project.path().join("app").join("indexer"), "").unwrap();
        executable(&project.path().join("app").join("indexer"));
        assert!(super::missing(project.path(), &indexer("app"), none).is_empty());
        let found = super::missing(project.path(), &indexer("."), none);
        assert!(found[0].starts_with("./indexer isn't an executable in the project"), "{found:?}");

        // Each tool a definition renders its policies with, once each, and its nested input; none for rendered manifests.
        let both = json!({"extractor": "tetragon-policies", "inputs": {
            "helm": {"chart": "c", "helmPath": "no-such-helm"},
            "kustomize": {"path": "k", "kustomizePath": "no-such-kustomize"}}});
        let found = super::missing(project.path(), &both, none);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found[0].contains("install Helm") && found[1].contains("install kustomize"),
            "{found:?}"
        );
        assert!(found[0].contains("or set inputs.helm.helmPath to the one to run"), "{found:?}");
        let mut rendered = both.clone();
        rendered["inputs"]["renderedManifestsPath"] = json!("out.yaml");
        assert!(super::missing(project.path(), &rendered, none).is_empty());

        // A prebuilt Go helper runs instead of go, and a command-output command its own program.
        let helper = json!({"extractor": "go-public-api", "inputs": {"goHelperPath": "./no-such-helper"}});
        let found = super::missing(project.path(), &helper, none);
        assert!(
            found[0].starts_with("./no-such-helper isn't an executable in the project, and go-public-api runs it"),
            "{found:?}"
        );
        let commands =
            json!({"extractor": "command-output", "inputs": {"commands": [{"id": "a", "label": "A", "command": ["no-such-tool", "x"]}]}});
        assert!(super::missing(project.path(), &commands, none)[0].starts_with("no-such-tool isn't on PATH"));

        // A JDK the definition grants JAVA_HOME for is looked for there.
        let home = tempfile::tempdir().unwrap();
        let java_home = home.path().display().to_string();
        let spring = json!({"extractor": "spring-di", "execution": {"environment": ["JAVA_HOME"]}});
        let variable = |name: &str| (name == "JAVA_HOME").then(|| java_home.clone());
        let found = super::missing(project.path(), &spring, variable);
        assert!(found[0].starts_with("spring-di runs javac from JAVA_HOME, but "), "{found:?}");
        assert!(found[0].contains("isn't an executable there"), "{found:?}");
        std::fs::create_dir_all(home.path().join("bin")).unwrap();
        let javac = home.path().join("bin").join(format!("javac{}", std::env::consts::EXE_SUFFIX));
        std::fs::write(&javac, "").unwrap();
        executable(&javac);
        assert!(super::missing(project.path(), &spring, variable).is_empty());
    }

    #[test]
    fn a_program_named_by_a_path_inside_the_repository_is_found_as_its_run_finds_it() {
        let project = tempfile::tempdir().unwrap();
        let venv = project.path().join(".venv").join("bin");
        std::fs::create_dir_all(&venv).unwrap();
        std::fs::write(venv.join("python"), "").unwrap();
        executable(&venv.join("python"));
        let definition = json!({"extractor": "python-public-api", "inputs": {"python": "./.venv/bin/python"}});
        let found = super::missing(project.path(), &definition, |_: &str| None);
        assert!(!found.iter().any(|found| found.starts_with("./.venv/bin/python")), "{found:?}");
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
    fn a_program_with_alternatives_is_missing_only_when_none_of_them_is_installed() {
        let project = tempfile::tempdir().unwrap();
        let none = |_: &str| None;
        let missing = projections_extractor_sdk::Program::fixed("programs-test-no-such-python", "install Python");
        let found = missing.clone().or(&["git"]);
        assert_eq!(super::unmet(project.path(), "python-public-api", &found, none), None);
        let unmet = super::unmet(
            project.path(),
            "python-public-api",
            &missing.or(&["programs-test-no-such-py"]),
            none,
        )
        .unwrap();
        assert!(
            unmet.starts_with("None of programs-test-no-such-python, programs-test-no-such-py is on PATH"),
            "{unmet}"
        );
    }
}
