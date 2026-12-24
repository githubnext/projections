//! Where a Java starter's SDK jar comes from, all in one place: the Java extractor SDK's
//! `projections-extractor-<version>.jar`, at this CLI's version, which `init --language java` copies into the
//! projection's `lib/` to be committed with it and declared in `extractor.sources`, which come from the definition's
//! revision on both sides of a comparison. `init` doesn't download: it copies the jar from a local directory that
//! [`JAVA_PACKAGES_VARIABLE`] names, else says how to fetch it from the release. Only this module knows where the jar
//! comes from.

use std::path::{Path, PathBuf};

/// A directory holding the Java extractor SDK's jar: the jar itself, or a Maven repository holding it (the release's
/// `githubnext-projections-maven-<version>.zip`, unzipped).
pub const JAVA_PACKAGES_VARIABLE: &str = "PROJECTIONS_JAVA_PACKAGES";
/// The directory beside the starter that holds the jar.
pub const LIB_DIRECTORY: &str = "lib";
/// The starter's `.gitignore`: its files are the extractor and its sources, which projections read from Git, so they
/// are committed even where the repository ignores `*.jar` or `lib/`, whether init copied the jar or someone fetched it.
pub const GITIGNORE: &str = "# The Java starter and the Java extractor SDK's jar, the extractor's sources, which projections read from Git:\n\
# commit them, even where the repository ignores such files.\n\
!/Extract.java\n\
!/lib/\n\
!/lib/**\n";
/// The jar's Maven group, as a path.
const GROUP_PATH: &str = "com/githubnext/projections";
/// The jar's artifact.
const ARTIFACT: &str = "projections-extractor";
/// Where GitHub releases' assets download from.
const RELEASES: &str = "https://github.com/githubnext/projections/releases/download";

/// The SDK's jar at `version`: `projections-extractor-<version>.jar`.
pub fn jar_name(version: &str) -> String {
    format!("{ARTIFACT}-{version}.jar")
}

/// The release asset holding the jar at `version`, a Maven repository.
pub fn release_zip(version: &str) -> String {
    format!("{RELEASES}/v{version}/githubnext-projections-maven-{version}.zip")
}

/// Where a starter's jar came from.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum JavaSdk {
    /// Copied from this file.
    Copied(PathBuf),
    /// Not found: `init` says how to fetch it into `destination`, repository-relative.
    Missing { destination: String },
}

/// The jar at `version` in the directory [`JAVA_PACKAGES_VARIABLE`] names, if it holds it.
pub fn local_jar(version: &str) -> Option<PathBuf> {
    let directory = std::env::var_os(JAVA_PACKAGES_VARIABLE).filter(|directory| !directory.is_empty())?;
    jar_in(Path::new(&directory), version)
}

/// The jar at `version` in `directory`: directly in it, or where a Maven repository keeps it.
pub fn jar_in(directory: &Path, version: &str) -> Option<PathBuf> {
    let name = jar_name(version);
    let in_repository = directory.join(GROUP_PATH).join(ARTIFACT).join(version).join(&name);
    [directory.join(&name), in_repository].into_iter().find(|path| path.is_file())
}

impl JavaSdk {
    /// What `init` says about the jar, after its next steps: nothing once it was copied, else how to fetch it.
    /// `reported` is the version this CLI reports (`<next>-dev.<commit>` for a development build), and `checkout` the
    /// source checkout a development build runs from. The jar's version is the release's, as the SDK's POM is.
    pub fn note(&self, reported: &str, checkout: Option<&Path>) -> String {
        let JavaSdk::Missing { destination } = self else {
            return String::new();
        };
        let version = super::VERSION;
        let name = jar_name(version);
        let local = format!(
            "or copy it there from a local copy; next time, set {JAVA_PACKAGES_VARIABLE} to a directory holding it (or the unzipped Maven repository) before init, and init copies it"
        );
        if reported.contains("-dev.") {
            let pack = checkout.map_or_else(
                || "node packages/extractors/sdk-java/scripts/release-asset.mjs DIR in the source checkout this build came from".to_owned(),
                |checkout| {
                    format!(
                        "node {} DIR",
                        ["packages", "extractors", "sdk-java", "scripts", "release-asset.mjs"]
                            .iter()
                            .fold(checkout.to_path_buf(), |path, part| path.join(part))
                            .display()
                    )
                },
            );
            return format!(
                "\nThe Java starter runs against the Java extractor SDK's {name}, which no release has for this development build. Pack it ({pack}, with JDK 22 or newer), unzip the zip it writes, and copy {GROUP_PATH}/{ARTIFACT}/{version}/{name} into {destination}/, {local}.\n"
            );
        }
        let zip = release_zip(version);
        format!(
            "\nThe Java starter runs against the Java extractor SDK's {name}, from this release's {zip}. Fetch it into {destination}/ and commit it with the projection:\n    curl -fLo projections-maven.zip {zip} && unzip -j projections-maven.zip '{GROUP_PATH}/{ARTIFACT}/{version}/{name}' -d {destination} && rm projections-maven.zip\n  {}.\n",
            capitalized(&local)
        )
    }
}

fn capitalized(text: &str) -> String {
    let mut characters = text.chars();
    characters
        .next()
        .map(|first| first.to_uppercase().chain(characters).collect())
        .unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn finds_the_jar_beside_it_or_in_an_unzipped_maven_repository() {
        let directory = tempfile::tempdir().unwrap();
        assert_eq!(jar_in(directory.path(), "1.2.3"), None);
        let nested = directory.path().join("com/githubnext/projections/projections-extractor/1.2.3");
        std::fs::create_dir_all(&nested).unwrap();
        std::fs::write(nested.join("projections-extractor-1.2.3.jar"), "").unwrap();
        assert_eq!(
            jar_in(directory.path(), "1.2.3"),
            Some(nested.join("projections-extractor-1.2.3.jar"))
        );
        assert_eq!(jar_in(directory.path(), "1.2.4"), None, "another version's jar is not this CLI's");
    }

    #[test]
    fn says_how_to_fetch_the_jar_and_a_development_build_how_to_pack_it() {
        let missing = JavaSdk::Missing {
            destination: "p/lib".into(),
        };
        let released = missing.note(super::super::VERSION, None);
        assert!(
            released.contains(&release_zip(super::super::VERSION)) && released.contains("-d p/lib"),
            "{released}"
        );
        let development = missing.note("9.9.9-dev.abc", Some(Path::new("/checkout")));
        assert!(
            development.contains("no release has") && development.contains("release-asset.mjs DIR"),
            "{development}"
        );
        assert!(!development.contains("curl"), "{development}");
        assert_eq!(JavaSdk::Copied(PathBuf::from("x.jar")).note("1.0.0", None), "");
    }
}
