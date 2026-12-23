//! Which Go a module needs, and what to do when the `go` that runs it is older: the Go built-ins' own rules, which
//! `projections explore` reads without running the module's Go, so it reports the same shortfall the extraction would
//! fail with.
//!
//! Go reads the requirement from the `go` and `toolchain` lines of the module's `go.mod`, or, when a `go.work` in its
//! directory or above makes it part of a workspace, from that file's ([`requirement`]). The built-ins run Go with
//! `GOTOOLCHAIN=local`, so a `go` older than the `go` line fails rather than switching to a newer toolchain; one granted
//! `GOTOOLCHAIN=auto` switches, downloading the toolchain unless its module cache holds it.

use std::cmp::Ordering;
use std::path::{Path, PathBuf};

/// The summary of a failure because the module needs a newer Go than the one that ran.
pub const NEWER_GO_NEEDED: &str = "The module needs a newer Go than the one that ran: install it on PATH or name it in inputs.goPath, or grant GOTOOLCHAIN=auto through execution.environment";

/// The variable that says which Go toolchain runs, and whether it may switch to another.
pub const VARIABLE: &str = "GOTOOLCHAIN";

/// The `GOTOOLCHAIN` the built-ins run Go with unless a definition grants another: it never switches toolchains.
pub const LOCAL: &str = "local";

/// What a module's Go files ask of the toolchain: the file Go reads them from, its `go` line and its `toolchain` line
/// (without its `go` prefix).
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Requirement {
    pub file: PathBuf,
    pub go: Option<String>,
    pub toolchain: Option<String>,
}

impl Requirement {
    /// The newest Go it names, which a `go` allowed to switch toolchains switches to when it is older.
    pub fn newest(&self) -> Option<&str> {
        match (self.go.as_deref(), self.toolchain.as_deref()) {
            (Some(go), Some(toolchain)) if compare(toolchain, go) == Ordering::Greater => Some(toolchain),
            (Some(go), _) => Some(go),
            (None, toolchain) => toolchain,
        }
    }
}

/// The requirement of the module in `module`, within the checkout at `root`: the nearest `go.work` at or above it
/// within `root`, when there is one, else its `go.mod`. `None` when neither names a version.
pub fn requirement(root: &Path, module: &Path) -> Option<Requirement> {
    let workspace = module
        .ancestors()
        .take_while(|ancestor| ancestor.starts_with(root))
        .map(|ancestor| ancestor.join("go.work"))
        .find(|file| file.is_file());
    let file = workspace.unwrap_or_else(|| module.join("go.mod"));
    let text = std::fs::read_to_string(&file).ok()?;
    let go = directive(&text, "go").filter(|version| valid(version)).map(str::to_owned);
    let toolchain = directive(&text, "toolchain")
        .and_then(|toolchain| toolchain.strip_prefix("go"))
        .filter(|version| valid(version))
        .map(str::to_owned);
    (go.is_some() || toolchain.is_some()).then_some(Requirement { file, go, toolchain })
}

/// The value of the last `name` directive in a `go.mod` or `go.work`, comments left out: its first word, after any
/// whitespace.
pub(crate) fn directive<'a>(text: &'a str, name: &str) -> Option<&'a str> {
    text.lines()
        .filter_map(|line| {
            let mut words = line.split("//").next()?.split_whitespace();
            (words.next()? == name).then(|| words.next()).flatten()
        })
        .next_back()
}

/// Whether `version` is a Go version as a directive writes one: `1.27`, `1.27.5`, `1.28rc1`.
pub fn valid(version: &str) -> bool {
    version.starts_with(|first: char| first.is_ascii_digit()) && version.chars().all(|c| c.is_ascii_alphanumeric() || c == '.')
}

/// The version a `go env GOVERSION` reports (`go1.27.4`, `go1.27.4 X:nocoverageredesign`), without its `go` prefix;
/// `None` for a development build (`devel go1.28-abcdef`), which is newer than any release it names.
pub fn running(goversion: &str) -> Option<String> {
    let version = goversion.split_whitespace().next()?.strip_prefix("go")?;
    valid(version).then(|| version.to_owned())
}

/// Go's order of versions: `1.27` (the language) before `1.27rc1` before `1.27.0` before `1.27.1`.
pub fn compare(left: &str, right: &str) -> Ordering {
    parse(left).cmp(&parse(right))
}

/// A version's parts in Go's order: major, minor, then the language version, its prereleases (`beta` before `rc`) and
/// its releases, each with its number.
fn parse(version: &str) -> (u64, u64, u8, u64) {
    let number = |text: &str| text.parse().unwrap_or(0);
    let (major, rest) = version.split_once('.').unwrap_or((version, ""));
    let digits = rest.find(|c: char| !c.is_ascii_digit()).unwrap_or(rest.len());
    let (minor, rest) = rest.split_at(digits);
    let (kind, at) = if let Some(patch) = rest.strip_prefix('.') {
        (3, number(patch))
    } else if let Some(candidate) = rest.strip_prefix("rc") {
        (2, number(candidate))
    } else if let Some(beta) = rest.strip_prefix("beta") {
        (1, number(beta))
    } else {
        (0, 0)
    };
    (number(major), number(minor), kind, at)
}

/// The versions in Go's own failure when the module needs a newer Go than one `GOTOOLCHAIN=local` keeps from
/// switching, `go: go.mod requires go >= 1.27.4 (running go 1.27.1; GOTOOLCHAIN=local)`: the one needed and the one
/// that ran.
pub fn reported(failure: &str) -> Option<(String, String)> {
    let rest = &failure[failure.find("requires go >= ")? + "requires go >= ".len()..];
    let (needed, rest) = rest.split_once(" (running go ")?;
    let (running, _) = rest.split_once("; GOTOOLCHAIN=local)")?;
    Some((needed.to_owned(), running.to_owned()))
}

/// What to do when the module needs Go `needed` and `GOTOOLCHAIN=local` keeps the `go` that runs from switching.
pub fn remedy(needed: &str) -> String {
    format!(
        "install Go {needed} and put it first on PATH or name it in inputs.goPath, or set GOTOOLCHAIN=auto and grant it \
         through execution.environment, so Go switches to go{needed} (from its module cache, or downloading it)"
    )
}

/// What the extraction says when the module needs Go `needed` and the `go` that ran is `running`.
pub fn advice(needed: &str, running: &str) -> String {
    format!(
        "The module needs Go {needed}, and this `go` is {running}. Projections runs Go with GOTOOLCHAIN=local, so it \
         never switches toolchains by itself: {}",
        remedy(needed)
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn versions_compare_in_gos_order() {
        let ordered = [
            "1.26.9",
            "1.27",
            "1.27beta1",
            "1.27rc1",
            "1.27rc2",
            "1.27.0",
            "1.27.4",
            "1.27.5",
            "1.28",
        ];
        for pair in ordered.windows(2) {
            assert_eq!(compare(pair[0], pair[1]), Ordering::Less, "{pair:?}");
        }
        assert_eq!(compare("1.27.5", "1.27.5"), Ordering::Equal);
        assert_eq!(running("go1.27.4 X:nocoverageredesign").as_deref(), Some("1.27.4"));
        assert_eq!(running("devel go1.28-abcdef Mon Jan 1"), None);
    }

    #[test]
    fn the_requirement_is_the_workspaces_when_there_is_one() {
        let root = std::env::temp_dir().join(format!("go-toolchain-requirement-{}", std::process::id()));
        let module = root.join("services/api");
        std::fs::create_dir_all(&module).unwrap();
        std::fs::write(
            module.join("go.mod"),
            "module example.com/api\n\ngo\t1.27.5 // as CI\n\ntoolchain go1.28.1\n",
        )
        .unwrap();
        let found = requirement(&root, &module).unwrap();
        assert_eq!((found.go.as_deref(), found.toolchain.as_deref()), (Some("1.27.5"), Some("1.28.1")));
        assert_eq!(found.newest(), Some("1.28.1"));
        std::fs::write(root.join("go.work"), "go 1.27.6\n\nuse ./services/api\n").unwrap();
        let found = requirement(&root, &module).unwrap();
        assert_eq!(found.file, root.join("go.work"));
        assert_eq!((found.go.as_deref(), found.newest()), (Some("1.27.6"), Some("1.27.6")));
        // A go.work above the checkout isn't the module's.
        assert_eq!(requirement(&module, &module).unwrap().file, module.join("go.mod"));
        std::fs::remove_dir_all(&root).unwrap();
    }
}
