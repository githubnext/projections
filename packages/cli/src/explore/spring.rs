//! `spring-di` proposals need Spring Boot: a `*Application.java` or
//! `*Application.kt` alone is any JVM application's entry point, such as an
//! Android `Application`. A detected application class must be annotated
//! `@SpringBootApplication`, or a Maven or Gradle build file must name
//! `org.springframework.boot`.

use std::path::Path;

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
    let annotation = regex::Regex::new(r"@(?:org\.springframework\.boot\.autoconfigure\.)?SpringBootApplication\b").expect("valid pattern");
    if matched
        .iter()
        .any(|(_, file)| read(&project.join(file)).is_some_and(|text| annotation.is_match(&text)))
    {
        return true;
    }
    files.iter().any(|file| {
        let name = file.rsplit('/').next().unwrap_or(file);
        build_file(name) && read(&project.join(file)).is_some_and(|text| text.contains("org.springframework.boot"))
    })
}

/// Whether `name` is a Maven or Gradle build file, or a Gradle version catalog
/// (where a build that applies plugins by alias names them).
fn build_file(name: &str) -> bool {
    [
        "pom.xml",
        "build.gradle",
        "build.gradle.kts",
        "settings.gradle",
        "settings.gradle.kts",
    ]
    .contains(&name)
        || name.ends_with(".versions.toml")
}

fn read(path: &Path) -> Option<String> {
    use std::io::Read;
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(MAX_FILE).read_to_string(&mut text).ok()?;
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::{excluded, uses_spring_boot};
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
}
