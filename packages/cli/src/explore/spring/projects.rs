//! `spring-di` proposals per project: when the Spring Boot applications of a repository (of microservices, say)
//! belong to several Maven or Gradle projects, each is proposed on its own, since the extractor reads one application
//! context at a time.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;

use super::super::{candidate, slug};
use super::{EXTRACTOR, annotated, build_directory};

/// The Maven or Gradle projects (`""` for the root) holding the `matched` Spring
/// Boot application classes (every matched class when none is annotated), each
/// with its first application's pattern and file. `None` when one is outside any build.
fn boot_projects<'a>(root: &Path, files: &[String], matched: &[(&'a str, &'a String)]) -> Option<BTreeMap<String, (&'a str, &'a String)>> {
    let directory = crate::project::directory(root);
    let annotated: Vec<(&str, &String)> = matched.iter().copied().filter(|(_, file)| annotated(&directory, file)).collect();
    let applications = if annotated.is_empty() { matched.to_vec() } else { annotated };
    let listed: std::collections::BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut projects = BTreeMap::new();
    for (pattern, application) in applications {
        projects
            .entry(build_directory(application, &listed)?.to_owned())
            .or_insert((pattern, application));
    }
    Some(projects)
}

/// One `spring-di` proposal per Spring Boot application project, when the
/// `matched` application classes belong to several (as in a repository of
/// microservices): the extractor reads one application context, so each names
/// its project. `None` for any other extractor, or a single project, which the
/// extractor's own proposal reads ([`super::prepare`]).
pub(in crate::explore) fn candidates(
    descriptor: &Value,
    root: &Path,
    files: &[String],
    matched: &[(&str, &String)],
    authored: &[&Value],
) -> Option<Vec<Value>> {
    if descriptor["id"] != EXTRACTOR {
        return None;
    }
    let projects = boot_projects(root, files, matched)?;
    if projects.len() < 2 {
        return None;
    }
    let mut seen = std::collections::BTreeSet::new();
    Some(
        projects
            .into_iter()
            .map(|(project, (pattern, application))| {
                let name = project.rsplit('/').next().unwrap_or(&project);
                let id = if project.is_empty() {
                    EXTRACTOR.to_owned()
                } else {
                    [slug(name), slug(&project)]
                        .into_iter()
                        .chain((2..).map(|number| format!("{}-{number}", slug(&project))))
                        .map(|suffix| format!("{EXTRACTOR}-{suffix}"))
                        .find(|id| !seen.contains(id))
                        .unwrap_or_default()
                };
                seen.insert(id.clone());
                let mut definition = descriptor["template"].clone();
                definition["id"] = json!(id);
                if !project.is_empty() {
                    definition["title"] = json!(format!("{}: {project}", descriptor["title"].as_str().unwrap_or(EXTRACTOR)));
                    definition["inputs"]["project"] = json!(project);
                }
                let adopted = authored
                    .iter()
                    .find(|item| {
                        item["id"] == id.as_str()
                            || (item["extractor"] == EXTRACTOR && item["inputs"]["project"].as_str().unwrap_or_default() == project)
                    })
                    .and_then(|item| item["id"].as_str());
                let basis = json!({"pattern": pattern, "count": 1, "examples": [application], "file": application, "project": project});
                candidate(descriptor, &id, basis, adopted, definition)
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::candidates;
    use serde_json::json;
    use std::fs;

    #[test]
    fn spring_boot_applications_in_several_projects_are_proposed_one_each() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let spring = "@SpringBootApplication\npublic class Application {}\n";
        // A repository of microservices, as spring-petclinic/spring-petclinic-microservices is.
        let applications: Vec<String> = ["customers-service", "vets-service", "api-gateway"]
            .iter()
            .map(|module| format!("spring-petclinic-{module}/src/main/java/org/example/Application.java"))
            .collect();
        for application in &applications {
            write(application, spring);
        }
        let mut files: Vec<String> = vec!["pom.xml".to_owned()];
        for module in ["customers-service", "vets-service", "api-gateway"] {
            files.push(format!("spring-petclinic-{module}/pom.xml"));
        }
        files.extend(applications.iter().cloned());
        let matched: Vec<(&str, &String)> = applications.iter().map(|file| ("**/*Application.java", file)).collect();
        let descriptor = json!({"id": "spring-di", "title": "Spring dependency injection",
            "template": {"id": "spring-di", "extractor": "spring-di", "renderer": "dependency-injection", "inputs": {}}});
        let adopted = json!({"id": "vets", "extractor": "spring-di", "inputs": {"project": "spring-petclinic-vets-service"}});
        let found = candidates(&descriptor, root.path(), &files, &matched, &[&adopted]).unwrap();
        let summary: Vec<(&str, &serde_json::Value, &serde_json::Value)> = found
            .iter()
            .map(|candidate| {
                (
                    candidate["id"].as_str().unwrap(),
                    &candidate["definition"]["inputs"]["project"],
                    &candidate["adopted"],
                )
            })
            .collect();
        assert_eq!(
            summary,
            [
                (
                    "spring-di-spring-petclinic-api-gateway",
                    &json!("spring-petclinic-api-gateway"),
                    &json!(null)
                ),
                (
                    "spring-di-spring-petclinic-customers-service",
                    &json!("spring-petclinic-customers-service"),
                    &json!(null)
                ),
                (
                    "spring-di-spring-petclinic-vets-service",
                    &json!("spring-petclinic-vets-service"),
                    &json!("vets")
                ),
            ]
        );
        assert_eq!(found[0]["basis"]["project"], "spring-petclinic-api-gateway");
        assert_eq!(found[0]["basis"]["file"], applications[2].as_str());
        // One project is the extractor's own proposal, which names it.
        assert!(candidates(&descriptor, root.path(), &files, &matched[..1], &[]).is_none());
        assert!(candidates(&json!({"id": "dotnet-di"}), root.path(), &files, &matched, &[]).is_none());
    }
}
