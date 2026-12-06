//! Whether the programs a built-in extractor runs (`terraform`, `helm`, the project's `node`) are installed: an
//! extraction that can't start one fails, and Projections never installs them.

use crate::extractors::Program;
use serde_json::Value;
use std::path::Path;

/// What `definition`'s built-in extractor runs that isn't installed, once each, with how to install it: a program its
/// project at `project` doesn't have on `PATH`, or under the directory its granted home variable names. `variable`
/// reads this process's environment.
pub(crate) fn missing(project: &Path, definition: &Value, variable: impl Fn(&str) -> Option<String> + Copy) -> Vec<String> {
    let extractor = definition["extractor"].as_str().unwrap_or_default();
    let mut seen = std::collections::BTreeSet::new();
    crate::extractors::programs(definition)
        .into_iter()
        .filter(|program| seen.insert(program.program.clone()))
        .filter_map(|program| unmet(project, extractor, &program, super::toolchains::granted(definition, variable)))
        .collect()
}

/// Why `program` can't run for `extractor`, if it can't.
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
        return (!path.is_file()).then(|| format!("{extractor} runs {name} from {home}, but {} doesn't exist: {fix}", path.display()));
    }
    let found = if crate::python::launches_python(name) {
        crate::python::find(name).is_some()
    } else {
        super::find_program(project, name).is_some()
    };
    (!found).then(|| {
        let place = if name.contains(['/', '\\']) { "in the project" } else { "on PATH" };
        format!("{name} isn't {place}, and {extractor} runs it: {fix}")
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
        // One in the project is found there.
        std::fs::write(project.path().join("tf"), "").unwrap();
        let local = json!({"extractor": "terraform-infrastructure", "inputs": {"terraformPath": "./tf"}});
        assert!(super::missing(project.path(), &local, none).is_empty());

        // Each tool a definition renders its policies with, once each.
        let both = json!({"extractor": "tetragon-policies", "inputs": {
            "helm": {"chart": "c", "helmPath": "no-such-helm"},
            "kustomize": {"path": "k", "kustomizePath": "no-such-kustomize"}}});
        let found = super::missing(project.path(), &both, none);
        assert_eq!(found.len(), 2, "{found:?}");
        assert!(
            found[0].contains("install Helm") && found[1].contains("install kustomize"),
            "{found:?}"
        );

        // A JDK the definition grants JAVA_HOME for is looked for there.
        let home = tempfile::tempdir().unwrap();
        let java_home = home.path().display().to_string();
        let spring = json!({"extractor": "spring-di", "execution": {"environment": ["JAVA_HOME"]}});
        let variable = |name: &str| (name == "JAVA_HOME").then(|| java_home.clone());
        let found = super::missing(project.path(), &spring, variable);
        assert!(found[0].starts_with("spring-di runs javac from JAVA_HOME, but "), "{found:?}");
        std::fs::create_dir_all(home.path().join("bin")).unwrap();
        std::fs::write(home.path().join("bin").join(format!("javac{}", std::env::consts::EXE_SUFFIX)), "").unwrap();
        assert!(super::missing(project.path(), &spring, variable).is_empty());
    }
}
