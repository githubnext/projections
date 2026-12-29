//! Whether the machine's Java runs `jpa-schema`'s program: the first `java` on `PATH` outside the checkout, as the
//! built-in finds it ([`java`]), 17 or newer. This asks that `java` only for its version, and never one inside the
//! checkout. A `java` missing from `PATH` altogether is reported as a missing program.

use projections_extractor_catalog::candidacy::{jpa_schema_java as java, jpa_schema_path};
use serde_json::Value;
use std::path::{Path, PathBuf};
use std::process::Command;

/// The built-in extractor that runs its program with the machine's Java.
const EXTRACTOR: &str = "jpa-schema";

/// The oldest Java the program runs on: the Java SDK's floor.
const MINIMUM: u32 = 17;

/// What to do when the machine's Java can't run the program.
const INSTALL: &str = "install a JDK or JRE 17 or newer (https://adoptium.net) on PATH, outside the repository";

/// Why the `java` that the `definition` (a `jpa-schema` one, of the project at `project` in the checkout at `root`)
/// would run can't run its program, if it can't.
pub(crate) fn need(root: &Path, project: &Path, definition: &Value) -> Option<String> {
    let path = std::env::var("PATH").ok();
    unmet(root, project, definition, path.as_deref(), feature)
}

/// [`need`], with the search path `path`, and `version` asking a `java` for its feature release, with the `PATH` it
/// runs with: the built-in's, without the repository's directories.
fn unmet(
    root: &Path,
    project: &Path,
    definition: &Value,
    path: Option<&str>,
    version: impl Fn(&Path, Option<&str>) -> Option<u32>,
) -> Option<String> {
    if definition["extractor"] != EXTRACTOR || definition["inputs"].get("snapshot").is_some() {
        return None;
    }
    let directories: Vec<PathBuf> = [root, project].iter().map(|directory| directory.to_path_buf()).collect();
    let found = match java(path, &directories) {
        Ok(found) => found,
        // Missing from every directory of `PATH`, it's a missing program ([`super::programs`]); one the generic check
        // would find (inside the repository, or in a relative directory) can't run the program, which says so here.
        Err(_) if !on_path(path, project) => return None,
        Err(error) => {
            return Some(format!(
                "{EXTRACTOR} runs its program with the machine's Java: {error:#}; {INSTALL}"
            ));
        }
    };
    let given = path.and_then(|path| jpa_schema_path(path, &directories));
    match version(&found, given.as_deref()) {
        Some(feature) if feature >= MINIMUM => None,
        Some(feature) => Some(format!(
            "{EXTRACTOR} runs its program with Java {MINIMUM} or newer, but {} is Java {feature}; {INSTALL}",
            found.display()
        )),
        None => Some(format!(
            "{EXTRACTOR} runs its program with Java {MINIMUM} or newer, but {} doesn't run; {INSTALL}",
            found.display()
        )),
    }
}

/// Whether any directory of `path`, a relative one found from `project` as the generic program check finds it, holds a
/// `java`.
fn on_path(path: Option<&str>, project: &Path) -> bool {
    let names = [JAVA.to_owned(), format!("{JAVA}{}", std::env::consts::EXE_SUFFIX)];
    std::env::split_paths(path.unwrap_or_default())
        .map(|directory| project.join(directory))
        .any(|directory| names.iter().any(|name| directory.join(name).is_file()))
}

/// The program the built-in runs its jar with.
const JAVA: &str = "java";

/// The feature release `java` reports (`17` for `openjdk version "17.0.2"`, `8` for `"1.8.0_402"`), or `None` when it
/// doesn't run, as macOS's `/usr/bin/java` doesn't without a Java installed. It runs outside the checkout, with only
/// `path` (the built-in's, without the repository's directories, so a launcher script never finds a program the
/// repository holds) and the system root, so no option of the user's reaches it.
fn feature(java: &Path, path: Option<&str>) -> Option<u32> {
    let mut command = Command::new(java);
    command.arg("-version").env_clear().current_dir(std::env::temp_dir());
    if let Some(path) = path {
        command.env("PATH", path);
    }
    if let Ok(root) = std::env::var("SystemRoot") {
        command.env("SystemRoot", root);
    }
    let output = command.output().ok().filter(|output| output.status.success())?;
    // A JVM writes it to stderr; a wrapper may write it to stdout.
    let said = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stderr),
        String::from_utf8_lossy(&output.stdout)
    );
    reported_feature(&said)
}

/// The feature release in what `java -version` says: the first quoted version, `1.<feature>` before Java 9.
fn reported_feature(said: &str) -> Option<u32> {
    let version = said.split('"').nth(1)?;
    let mut parts = version.split(['.', '_', '-', '+']);
    let first: u32 = parts.next()?.parse().ok()?;
    if first == 1 { parts.next()?.parse().ok() } else { Some(first) }
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    /// A script at `file` that may run.
    fn executable(file: &Path) {
        std::fs::create_dir_all(file.parent().unwrap()).unwrap();
        std::fs::write(file, "#!/bin/sh\n").unwrap();
        #[cfg(unix)]
        {
            use std::os::unix::fs::PermissionsExt;
            std::fs::set_permissions(file, std::fs::Permissions::from_mode(0o755)).unwrap();
        }
    }

    #[test]
    fn java_versions_read_as_their_feature_release() {
        assert_eq!(reported_feature("openjdk version \"17.0.2\" 2022-01-18"), Some(17));
        assert_eq!(reported_feature("openjdk version \"21\" 2023-09-19"), Some(21));
        assert_eq!(reported_feature("java version \"1.8.0_402\""), Some(8));
        assert_eq!(reported_feature("Unable to locate a Java Runtime."), None);
    }

    #[cfg(unix)]
    #[test]
    fn an_old_java_or_one_only_in_the_checkout_is_a_need() {
        let checkout = tempfile::tempdir().unwrap();
        let tools = tempfile::tempdir().unwrap();
        let checkout_bin = checkout.path().join("bin");
        executable(&checkout_bin.join("java"));
        executable(&tools.path().join("java"));
        let schema = json!({"extractor": "jpa-schema"});
        let both = std::env::join_paths([&checkout_bin, &tools.path().to_path_buf()]).unwrap();
        let both = both.to_str();
        // The machine's Java, outside the checkout, is the one asked.
        let asked = |java: &Path, given: Option<&str>| {
            // It runs with the built-in's PATH: the checkout's directory is left out.
            assert!(!given.unwrap_or_default().contains(checkout_bin.to_str().unwrap()), "{given:?}");
            assert!(!java.starts_with(checkout.path()), "{}", java.display());
            Some(11)
        };
        let found = unmet(checkout.path(), checkout.path(), &schema, both, asked).unwrap();
        assert!(found.contains("is Java 11"), "{found}");
        assert_eq!(unmet(checkout.path(), checkout.path(), &schema, both, |_, _| Some(21)), None);
        assert!(
            unmet(checkout.path(), checkout.path(), &schema, both, |_, _| None)
                .unwrap()
                .contains("doesn't run")
        );
        // Only inside the checkout, it never runs.
        let only = checkout_bin.to_str();
        let found = unmet(checkout.path(), checkout.path(), &schema, only, |_, _| unreachable!("never asked")).unwrap();
        assert!(found.contains("inside the repository"), "{found}");
        // A relative `PATH` entry the generic check would resolve from the project is refused too.
        let found = unmet(checkout.path(), checkout.path(), &schema, Some("bin"), |_, _| {
            unreachable!("never asked")
        })
        .unwrap();
        assert!(found.contains("runs its program with the machine's Java"), "{found}");
        // With no `java` anywhere on `PATH`, it's a missing program, which another check reports.
        assert_eq!(
            unmet(checkout.path(), checkout.path(), &schema, Some("/nonexistent"), |_, _| None),
            None
        );
        // A snapshot runs no Java, and other extractors need none.
        let snapshot = json!({"extractor": "jpa-schema", "inputs": {"snapshot": "schema.json"}});
        assert_eq!(unmet(checkout.path(), checkout.path(), &snapshot, only, |_, _| None), None);
        assert_eq!(
            unmet(
                checkout.path(),
                checkout.path(),
                &json!({"extractor": "spring-di"}),
                only,
                |_, _| None
            ),
            None
        );
    }
}
