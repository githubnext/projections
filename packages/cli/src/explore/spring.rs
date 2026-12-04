//! `spring-di` proposals need Spring Boot: a `*Application.java` or
//! `*Application.kt` alone is any JVM application's entry point, such as an
//! Android `Application`. A detected application class must be annotated
//! `@SpringBootApplication`, or a Maven or Gradle build file must name
//! `org.springframework.boot`. When every Spring Boot application class
//! belongs to one Maven or Gradle project below the root, the proposal names it
//! (`inputs.project`), since the extractor runs the build at the root otherwise.
//! When they belong to several projects (microservices), each project is proposed
//! on its own: the extractor reads one application context at a time.

use serde_json::{Value, json};
use std::collections::BTreeMap;
use std::path::Path;
use std::sync::LazyLock;

use super::{candidate, slug};

const EXTRACTOR: &str = "spring-di";

/// Bytes read at most from one file, for the Spring Boot evidence.
const MAX_FILE: u64 = 1024 * 1024;

/// Whether `extractor` is `spring-di` and the project doesn't use Spring Boot.
pub(super) fn excluded(extractor: &str, root: &Path, files: &[String], matched: &[(&str, &String)]) -> bool {
    extractor == EXTRACTOR && !uses_spring_boot(root, files, matched)
}

/// Whether the project in the repository at `root`, whose files are `files`
/// (relative to it), uses Spring Boot: one of the `matched` application classes
/// is a Spring Boot application, or a build file applies or depends on it.
fn uses_spring_boot(root: &Path, files: &[String], matched: &[(&str, &String)]) -> bool {
    let project = crate::project::directory(root);
    if matched.iter().any(|(_, file)| annotated(&project, file)) {
        return true;
    }
    files.iter().any(|file| {
        let name = file.rsplit('/').next().unwrap_or(file);
        build_file(name) && read(&project.join(file)).is_some_and(|text| text.contains("org.springframework.boot"))
    })
}

/// Sets a `spring-di` proposal's `inputs.project` to the [`project`] its
/// application belongs to, when there is one.
pub(super) fn name_project(
    definition: &mut serde_json::Value,
    extractor: &str,
    root: &Path,
    files: &[String],
    matched: &[(&str, &String)],
) {
    if let Some(project) = project(extractor, root, files, matched) {
        definition["inputs"]["project"] = serde_json::json!(project);
    }
}

/// The directory of the one Maven or Gradle project, below the root, that holds
/// the `matched` Spring Boot application classes (every matched class when none
/// is annotated) of the project at `root`, whose files are `files`. `None` for
/// any other extractor, an application at the root, one outside any build, or
/// applications in several projects.
fn project(extractor: &str, root: &Path, files: &[String], matched: &[(&str, &String)]) -> Option<String> {
    if extractor != EXTRACTOR {
        return None;
    }
    let projects = applications(root, files, matched)?;
    let mut projects = projects.keys();
    match (projects.next(), projects.next()) {
        (Some(project), None) if !project.is_empty() => Some(project.clone()),
        _ => None,
    }
}

/// The Maven or Gradle projects (`""` for the root) holding the `matched` Spring
/// Boot application classes (every matched class when none is annotated), each
/// with its first application's pattern and file. `None` when one is outside any build.
fn applications<'a>(root: &Path, files: &[String], matched: &[(&'a str, &'a String)]) -> Option<BTreeMap<String, (&'a str, &'a String)>> {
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
/// extractor's own proposal reads ([`name_project`]).
pub(super) fn candidates(
    descriptor: &Value,
    root: &Path,
    files: &[String],
    matched: &[(&str, &String)],
    authored: &[&Value],
) -> Option<Vec<Value>> {
    if descriptor["id"] != EXTRACTOR {
        return None;
    }
    let projects = applications(root, files, matched)?;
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

/// The nearest directory above `file` with a build file spring-di builds, `""`
/// for the root.
fn build_directory<'a>(file: &'a str, listed: &std::collections::BTreeSet<&str>) -> Option<&'a str> {
    let mut directory = file;
    while let Some((parent, _)) = directory.rsplit_once('/') {
        directory = parent;
        if PROJECT_FILES
            .iter()
            .any(|name| listed.contains(format!("{directory}/{name}").as_str()))
        {
            return Some(directory);
        }
    }
    PROJECT_FILES.iter().any(|name| listed.contains(name)).then_some("")
}

/// The files that make a directory a project spring-di can build.
const PROJECT_FILES: [&str; 5] = [
    "pom.xml",
    "build.gradle",
    "build.gradle.kts",
    "settings.gradle",
    "settings.gradle.kts",
];

/// Whether the application class `file` in `project` is annotated `@SpringBootApplication`.
fn annotated(project: &Path, file: &str) -> bool {
    static ANNOTATION: LazyLock<regex::Regex> = LazyLock::new(|| {
        regex::Regex::new(r"@(?:org\.springframework\.boot\.autoconfigure\.)?SpringBootApplication\b").expect("valid pattern")
    });
    read(&project.join(file)).is_some_and(|text| ANNOTATION.is_match(&text))
}

/// Whether `name` is a Maven or Gradle build file, or a Gradle version catalog
/// (where a build that applies plugins by alias names them).
fn build_file(name: &str) -> bool {
    PROJECT_FILES.contains(&name) || name.ends_with(".versions.toml")
}

fn read(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(MAX_FILE).read_to_string(&mut text).ok()?;
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::{candidates, excluded, project, uses_spring_boot};
    use serde_json::json;
    use std::fs;

    #[test]
    fn spring_di_needs_a_spring_boot_application_or_build() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        // An Android application with Hilt, as android/nowinandroid has.
        let android = "app/src/main/kotlin/com/example/NiaApplication.kt".to_owned();
        write(
            &android,
            "@HiltAndroidApp\nclass NiaApplication : Application(), ImageLoaderFactory {\n    override fun onCreate() { super.onCreate() }\n}\n",
        );
        write(
            "app/build.gradle.kts",
            "plugins {\n    alias(libs.plugins.nowinandroid.android.application)\n    alias(libs.plugins.nowinandroid.hilt)\n}\n",
        );
        write(
            "gradle/libs.versions.toml",
            "[plugins]\nandroid-application = { id = \"com.android.application\", version.ref = \"androidGradlePlugin\" }\n",
        );
        let mut files = vec![
            "app/build.gradle.kts".to_owned(),
            android.clone(),
            "gradle/libs.versions.toml".to_owned(),
        ];
        let matched = [("**/*Application.kt", &android)];
        assert!(!uses_spring_boot(root.path(), &files, &matched));
        assert!(excluded("spring-di", root.path(), &files, &matched));
        assert!(!excluded("prisma-schema", root.path(), &files, &matched));

        // A Spring Boot plugin in the version catalog is evidence, as in the build file itself.
        write(
            "gradle/libs.versions.toml",
            "[plugins]\nspring-boot = { id = \"org.springframework.boot\", version = \"3.4.0\" }\n",
        );
        assert!(uses_spring_boot(root.path(), &files, &matched));

        // So is the annotation on a detected application class, without any build file.
        let application = "api/src/main/java/com/example/OrdersApplication.java".to_owned();
        write(
            &application,
            "@SpringBootApplication\npublic class OrdersApplication {\n    public static void main(String[] args) {}\n}\n",
        );
        files = vec![android.clone(), application.clone()];
        assert!(uses_spring_boot(root.path(), &files, &[("**/*Application.java", &application)]));
        assert!(!uses_spring_boot(root.path(), &files, &matched));
    }

    #[test]
    fn a_spring_boot_application_below_the_root_names_its_project() {
        let root = tempfile::tempdir().unwrap();
        let write = |path: &str, text: &str| {
            let path = root.path().join(path);
            fs::create_dir_all(path.parent().unwrap()).unwrap();
            fs::write(path, text).unwrap();
        };
        let application = |module: &str, name: &str| format!("{module}/src/main/java/com/example/{name}Application.java");
        let spring = "@SpringBootApplication\npublic class Application {}\n";
        // A polyglot monorepo with one Spring Boot application under samples/, as microsoft/aspire-samples has.
        let api = application("samples/spring-petclinic/api", "PetclinicApi");
        write(&api, spring);
        let files = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        let monorepo = files(&["samples/golang-api/go.mod", "samples/spring-petclinic/api/pom.xml", &api]);
        let matched = [("**/*Application.java", &api)];
        assert_eq!(
            project("spring-di", root.path(), &monorepo, &matched).as_deref(),
            Some("samples/spring-petclinic/api")
        );
        assert_eq!(project("dotnet-di", root.path(), &monorepo, &matched), None);
        // An application in the root project keeps the extractor's default.
        let single = application("", "Petclinic").trim_start_matches('/').to_owned();
        write(&single, spring);
        assert_eq!(
            project(
                "spring-di",
                root.path(),
                &files(&["pom.xml", &single]),
                &[("**/*Application.java", &single)]
            ),
            None
        );
        // So do applications in several projects, and one outside any build.
        let customers = application("customers-service", "CustomersService");
        let vets = application("vets-service", "VetsService");
        write(&customers, spring);
        write(&vets, spring);
        let modules = files(&["pom.xml", "customers-service/pom.xml", "vets-service/pom.xml", &customers, &vets]);
        let both = [("**/*Application.java", &customers), ("**/*Application.java", &vets)];
        assert_eq!(project("spring-di", root.path(), &modules, &both), None);
        assert_eq!(project("spring-di", root.path(), &files(&[&api]), &matched), None);
        // An application class that isn't Spring Boot's doesn't count as another project.
        let android = "app/src/main/kotlin/com/example/NiaApplication.kt".to_owned();
        write(&android, "@HiltAndroidApp\nclass NiaApplication : Application()\n");
        let mixed = files(&["app/build.gradle.kts", &android, "samples/spring-petclinic/api/pom.xml", &api]);
        assert_eq!(
            project(
                "spring-di",
                root.path(),
                &mixed,
                &[("**/*Application.kt", &android), ("**/*Application.java", &api)]
            )
            .as_deref(),
            Some("samples/spring-petclinic/api")
        );
    }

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
