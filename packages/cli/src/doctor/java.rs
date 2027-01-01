//! Whether the machine's Java runs `jpa-schema`'s program: the first `java` on `PATH`, as the built-in finds it
//! ([`java`]), 17 or newer. This asks that `java` only for its version. It's asked only where the extraction starts the program ([`starts_java`]): a snapshot, an invalid input
//! and a checkout with no Java or Kotlin source to discover need no Java. The generic missing-program check leaves this
//! `java` to it ([`checks_its_own_java`]).

use projections_extractor_catalog::candidacy::{jpa_schema_java as java, jpa_schema_path, jpa_schema_starts_java as starts_java};
use serde_json::Value;
use std::path::Path;
use std::process::Command;

/// The built-in extractor that runs its program with the machine's Java.
const EXTRACTOR: &str = "jpa-schema";

/// The oldest Java the program runs on: the Java SDK's floor.
const MINIMUM: u32 = 17;

/// What to do when the machine's Java can't run the program.
const INSTALL: &str = "install a JDK or JRE 17 or newer (https://adoptium.net) on PATH";

/// Whether `extractor`'s `java` is checked here, not by the generic missing-program check.
pub(crate) fn checks_its_own_java(extractor: &str) -> bool {
    extractor == EXTRACTOR
}

/// Why the `java` that the `definition` (a `jpa-schema` one, whose project's files, relative to it, are `files`) would
/// run can't run its program, if it would start it and can't.
pub(crate) fn need(files: &[String], definition: &Value) -> Option<String> {
    let path = std::env::var("PATH").ok();
    unmet(files, definition, path.as_deref(), feature)
}

/// [`need`], with the search path `path`, and `version` asking a `java` for its feature release, with the `PATH` it
/// runs with: the built-in's, its absolute directories.
fn unmet(files: &[String], definition: &Value, path: Option<&str>, version: impl Fn(&Path, Option<&str>) -> Option<u32>) -> Option<String> {
    if crate::extractors::builtin(definition) != Some(EXTRACTOR) || !starts_java(definition, files) {
        return None;
    }
    let found = match java(path) {
        Ok(found) => found,
        // Missing, or only in a relative directory of `PATH`: none it would run.
        Err(error) => {
            return Some(format!(
                "{EXTRACTOR} runs its program with the machine's Java: {error:#}; {INSTALL}"
            ));
        }
    };
    let given = path.map(jpa_schema_path);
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

/// The feature release `java` reports (`17` for `openjdk version "17.0.2"`, `8` for `"1.8.0_402"`), or `None` when it
/// doesn't run, as macOS's `/usr/bin/java` doesn't without a Java installed. It runs outside the checkout, with only
/// `path` (the built-in's) and the system root, so no option of the user's reaches it.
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
    fn an_old_or_missing_java_is_a_need() {
        let checkout = tempfile::tempdir().unwrap();
        let tools = tempfile::tempdir().unwrap();
        let checkout_bin = checkout.path().join("bin");
        executable(&checkout_bin.join("java"));
        executable(&tools.path().join("java"));
        let schema = json!({"extractor": "jpa-schema"});
        let sources = ["src/main/java/Order.java".to_owned()];
        let both = std::env::join_paths([&checkout_bin, &tools.path().to_path_buf()]).unwrap();
        let both = both.to_str();
        // The first on PATH is the one asked, the checkout's own included.
        let asked = |java: &Path, _: Option<&str>| {
            assert!(java.starts_with(&checkout_bin), "{}", java.display());
            Some(11)
        };
        let found = unmet(&sources, &schema, both, asked).unwrap();
        assert!(found.contains("is Java 11"), "{found}");
        assert_eq!(unmet(&sources, &schema, both, |_, _| Some(21)), None);
        assert!(unmet(&sources, &schema, both, |_, _| None).unwrap().contains("doesn't run"));
        let only = checkout_bin.to_str();
        // A relative `PATH` entry the generic check would resolve from the project is refused too.
        let found = unmet(&sources, &schema, Some("bin"), |_, _| unreachable!("never asked")).unwrap();
        assert!(found.contains("runs its program with the machine's Java"), "{found}");
        // With no `java` on `PATH` at all, it's a need too: the generic program check leaves it to this one.
        let found = unmet(&sources, &schema, Some("/nonexistent"), |_, _| None).unwrap();
        assert!(found.contains("isn't on PATH"), "{found}");
        // A project with no Java or Kotlin source to discover starts no Java, as the extraction doesn't.
        let none = ["README.md".to_owned(), "src/test/java/Fixture.java".to_owned()];
        assert_eq!(unmet(&none, &schema, Some("/nonexistent"), |_, _| None), None);
        // Sources it selects start it, whatever the checkout holds.
        let selected = json!({"extractor": "jpa-schema", "inputs": {"sources": ["src"]}});
        assert!(unmet(&none, &selected, Some("/nonexistent"), |_, _| { None }).is_some());
        // A snapshot runs no Java, and other extractors need none.
        let snapshot = json!({"extractor": "jpa-schema", "inputs": {"snapshot": "schema.json"}});
        assert_eq!(unmet(&sources, &snapshot, only, |_, _| None), None);
        assert_eq!(unmet(&sources, &json!({"extractor": "spring-di"}), only, |_, _| None), None);
    }
}
