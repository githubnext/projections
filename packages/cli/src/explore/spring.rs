//! `spring-di` proposals need Spring Boot: a `*Application.java` or
//! `*Application.kt` alone is any JVM application's entry point, such as an
//! Android `Application`. A detected application class must be annotated
//! `@SpringBootApplication`, or a Maven or Gradle build file must name
//! `org.springframework.boot`. When every Spring Boot application class
//! belongs to one Maven or Gradle project below the root, the proposal names it
//! (`inputs.project`), since the extractor runs the build at the root otherwise;
//! when they belong to several, or to none, and the root has no build to run,
//! the proposal needs `inputs.project` set.

use std::path::Path;
use std::sync::LazyLock;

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

/// Prepares a `spring-di` proposal: sets `inputs.project` to the [`project`]
/// its application belongs to, when there is one, and otherwise returns the
/// configuration it needs when the root has no Maven or Gradle build to run.
/// Nothing for any other extractor.
pub(super) fn prepare(
    definition: &mut serde_json::Value,
    extractor: &str,
    root: &Path,
    files: &[String],
    matched: &[(&str, &String)],
) -> Vec<serde_json::Value> {
    if extractor != EXTRACTOR {
        return Vec::new();
    }
    if let Some(project) = project(extractor, root, files, matched) {
        definition["inputs"]["project"] = serde_json::json!(project);
        return Vec::new();
    }
    if PROJECT_FILES.iter().any(|name| files.iter().any(|file| file == name)) {
        return Vec::new();
    }
    let listed: std::collections::BTreeSet<&str> = files.iter().map(String::as_str).collect();
    // Each application's project, or the application itself when no build holds it.
    let found: std::collections::BTreeSet<String> = applications(root, matched)
        .into_iter()
        .map(|application| build_directory(application, &listed).map_or_else(|| application.clone(), str::to_owned))
        .collect();
    vec![serde_json::json!({"kind": "configuration", "message": format!(
        "the repository's root has no Maven or Gradle build to run, and no one project below it holds every Spring Boot application ({}): set inputs.project to the application's project directory",
        found.iter().take(5).cloned().collect::<Vec<_>>().join(", ")
    )})]
}

/// The `matched` Spring Boot application classes of the project at `root`:
/// those annotated `@SpringBootApplication`, or every matched class when none is.
fn applications<'a>(root: &Path, matched: &[(&str, &'a String)]) -> Vec<&'a String> {
    let directory = crate::project::directory(root);
    let annotated: Vec<&String> = matched
        .iter()
        .map(|(_, file)| *file)
        .filter(|file| annotated(&directory, file))
        .collect();
    if annotated.is_empty() {
        matched.iter().map(|(_, file)| *file).collect()
    } else {
        annotated
    }
}

/// The directory of the one Maven or Gradle project, below the root, that holds
/// the [`applications`] of the project at `root`, whose files are `files`.
/// `None` for any other extractor, an application at the root, one outside any
/// build, or applications in several projects.
fn project(extractor: &str, root: &Path, files: &[String], matched: &[(&str, &String)]) -> Option<String> {
    if extractor != EXTRACTOR {
        return None;
    }
    let listed: std::collections::BTreeSet<&str> = files.iter().map(String::as_str).collect();
    let mut projects = std::collections::BTreeSet::new();
    for application in applications(root, matched) {
        projects.insert(build_directory(application, &listed)?);
    }
    let mut projects = projects.into_iter();
    match (projects.next(), projects.next()) {
        (Some(project), None) if !project.is_empty() => Some(project.to_owned()),
        _ => None,
    }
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
    use super::{excluded, prepare, project, uses_spring_boot};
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
        // Without a build at the root to run, applications in several projects need one named.
        let mut definition = serde_json::json!({"id": "spring-di", "extractor": "spring-di"});
        let monorepo = files(&["customers-service/pom.xml", "vets-service/pom.xml", "web/go.mod", &customers, &vets]);
        let needs = prepare(&mut definition, "spring-di", root.path(), &monorepo, &both);
        assert!(definition.get("inputs").is_none(), "{definition}");
        assert_eq!(needs.len(), 1, "{needs:?}");
        assert_eq!(needs[0]["kind"], "configuration");
        let message = needs[0]["message"].as_str().unwrap();
        assert!(message.contains("(customers-service, vets-service)"), "{message}");
        // With one, it's named; with a build at the root, the root's build runs them.
        let needs = prepare(
            &mut definition,
            "spring-di",
            root.path(),
            &files(&["samples/golang-api/go.mod", "samples/spring-petclinic/api/pom.xml", &api]),
            &matched,
        );
        assert!(needs.is_empty(), "{needs:?}");
        assert_eq!(definition["inputs"]["project"], "samples/spring-petclinic/api");
        assert!(prepare(&mut serde_json::json!({}), "spring-di", root.path(), &modules, &both).is_empty());
        assert!(prepare(&mut serde_json::json!({}), "dotnet-di", root.path(), &monorepo, &both).is_empty());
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
}
