//! What spring-di shares with its helper, and the `javac` options its compilations use.

/// The stderr line that precedes the helper's diagnosis of its failure, the
/// last thing it writes, on one line (`Constants.FAILURE_MARKER` in `helper/`).
pub(crate) const FAILURE_MARKER: &str = "Projections.Spring failure:";

/// `javac` options that keep a compilation that succeeds from writing warnings
/// (`-nowarn`) or notes (`-XDsuppressNotes`, such as "Recompile with
/// -Xlint:deprecation for details"), with their count. They say nothing about
/// the extraction, and a failure's diagnostics would end with them.
pub(crate) const QUIET_JAVAC: [&str; 2] = ["-nowarn", "-XDsuppressNotes"];

/// Where the Gradle init script (`GRADLE_INIT`) lists [`QUIET_JAVAC`] for every
/// Java compilation of the project's build.
pub(crate) const QUIET_JAVAC_PLACEHOLDER: &str = "PROJECTIONS_QUIET_JAVAC";
