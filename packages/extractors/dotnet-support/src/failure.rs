//! A failed build, reported as the extractor protocol's failure report (docs/contracts/extractors.md#failures-and-warnings):
//! which project failed to build, how many errors, and the first of them at its file and line relative to the project,
//! rather than the raw MSBuild line with the workspace's absolute paths. Errors a build can't resolve names for are
//! often code the repository generates before it builds, which a workspace doesn't run unless prepare steps do.

use projections_extractor_sdk::{Context, Diagnostic, Failed, Failure, fail, slashed};
use std::collections::BTreeSet;
use std::path::Path;

/// `error` reported as failing for `summary`, its own text the first error's message, at `path` when it names one. An
/// error that already reports a failure is kept, so the more precise summary wins
/// (.decisions/0034-failure-summaries-are-the-sdks-words.md).
pub(crate) fn failing(summary: &str, path: Option<&str>, error: anyhow::Error) -> anyhow::Error {
    // A failure added as context is found by the error, not by its chain.
    if error.downcast_ref::<Failed>().is_some() || error.chain().any(|cause| cause.is::<Failed>()) {
        return error;
    }
    let mut first = Diagnostic::new(format!("{error:#}"));
    if let Some(path) = path {
        first = first.at(path, None);
    }
    fail(summary, Some(first))
}

/// The failure of `inputs.<name>` that isn't a nonempty string, for `error`.
pub(crate) fn invalid_input(name: &str, error: anyhow::Error) -> anyhow::Error {
    failing(&format!("inputs.{name} isn't a nonempty string: set it to one"), None, error)
}

/// The summary of a build that failed without an error MSBuild located.
const BUILD_FAILED: &str = "The project's build failed: make it build with this dotnet where extraction runs";

/// Compiler errors that a name the sources use doesn't exist: C#'s missing name (`CS0103`), type or namespace
/// (`CS0246`, `CS0234`), and Visual Basic's and F#'s. Most often the name is one the repository generates before it
/// builds (resource classes, a type catalog), which [`GENERATED_HINT`] says.
const MISSING_NAMES: [&str; 5] = ["CS0103", "CS0246", "CS0234", "BC30451", "FS0039"];

/// What a build whose first error is a missing name ([`MISSING_NAMES`]) adds to its summary.
const GENERATED_HINT: &str = "a name its sources use doesn't exist, which the repository may generate before it builds (resource classes, a build script): run that generation in prepare steps in .github/projections/environment.json so a workspace has it";

/// One MSBuild error line, parsed: `path(line,column): error CODE: message [project]`, each part but the message
/// optional.
#[derive(Debug, PartialEq, Eq)]
struct Error {
    path: Option<String>,
    line: Option<u64>,
    column: Option<u64>,
    code: Option<String>,
    message: String,
    project: Option<String>,
}

/// The failure report for the failed build in `error`'s chain of `project` (relative to the project directory), when
/// MSBuild reported an error line; `error`, abridged, otherwise. What the build said stays on stderr, as diagnostics.
pub(crate) fn build(cx: &Context, project: &str, error: anyhow::Error) -> anyhow::Error {
    let Some(failure) = error.chain().find_map(|cause| cause.downcast_ref::<Failure>()) else {
        return unlocated(project, error);
    };
    let said = format!(
        "{}\n{}",
        String::from_utf8_lossy(&failure.stdout),
        String::from_utf8_lossy(&failure.stderr)
    );
    let errors = errors(&said);
    let Some(first) = errors.first() else {
        return unlocated(project, error);
    };
    let roots = Roots {
        project: cx.root(),
        repository: cx.repository_root(),
    };
    // A path a compiler reported relative (`GenerateFullPaths=false`) is relative to the project that built it: the
    // one the line names, else the one requested.
    let requested = cx.root().join(project);
    let base = first
        .project
        .as_deref()
        .map_or(requested.as_path(), Path::new)
        .parent()
        .unwrap_or(cx.root());
    let failed = first
        .project
        .as_deref()
        .map_or_else(|| project.to_owned(), |path| roots.relative(path));
    let mut summary = format!(
        "The build of {failed} failed with {} {}",
        errors.len(),
        if errors.len() == 1 { "error" } else { "errors" }
    );
    if first.code.as_deref().is_some_and(|code| MISSING_NAMES.contains(&code)) {
        summary.push_str(&format!(": {GENERATED_HINT}"));
    }
    let mut located = Diagnostic::new(&first.message);
    if let Some(path) = &first.path {
        located = located.at(roots.relative(&base.join(path).to_string_lossy()), first.line);
        if let Some(column) = first.column {
            located = located.column(column);
        }
    }
    if let Some(code) = &first.code {
        located = located.code(code);
    }
    // What MSBuild said, errors first, for the log.
    cx.diagnose(&format!("{:#}", crate::abridged(error)));
    fail(summary, Some(located))
}

/// The failure of the build of `project` whose `error` locates no error: a requirement of the toolchain's as the
/// toolchain reports it ([`crate::reported`]), else that the build failed, at the project, with what `dotnet` said.
fn unlocated(project: &str, error: anyhow::Error) -> anyhow::Error {
    let error = crate::toolchain::reported(crate::abridged(error));
    failing(BUILD_FAILED, Some(project), error)
}

/// The distinct errors the failed `dotnet` command in `error`'s chain reported, in order, from all it said
/// ([`crate::said_in_full`]): each `CODE: message`, or its message when it has no code, without the paths MSBuild puts
/// around it or a URL's credentials. A warning is none, even one that quotes an error.
pub fn reported_errors(error: &anyhow::Error) -> Vec<String> {
    errors(&crate::said_in_full(error))
        .into_iter()
        .map(|error| match error.code {
            Some(code) => format!("{code}: {}", error.message),
            None => error.message,
        })
        .collect()
}

/// The distinct error lines of what a build said, parsed, in order.
fn errors(said: &str) -> Vec<Error> {
    let mut seen = BTreeSet::new();
    said.lines()
        .map(str::trim)
        // MSBuild repeats each error in its summary.
        .filter(|line| seen.insert(*line))
        .filter_map(parse)
        .collect()
}

/// An MSBuild error line, parsed; `None` for any other line, a warning that quotes an error (`warning : error: …`)
/// included: a line is what its first marker says it is ([`crate::output::kind`]).
fn parse(line: &str) -> Option<Error> {
    if crate::output::kind(line) != crate::output::Kind::Error {
        return None;
    }
    let (line, project) = match project_suffix(line) {
        Some((rest, project)) => (rest.trim_end(), Some(project.to_owned())),
        None => (line, None),
    };
    let at = crate::output::marker(line, "error")?;
    let rest = line[at + "error".len()..].trim_start();
    let (code, message) = rest.split_once(':')?;
    let code = code.trim();
    let message = message.trim();
    if message.is_empty() {
        return None;
    }
    let location = line[..at].trim_end().trim_end_matches(':').trim_end();
    let (path, line_number, column) = match location_parts(location) {
        (Some(path), ..) if tool_origin(&path) => (None, None, None),
        parts => parts,
    };
    Some(Error {
        path,
        line: line_number,
        column,
        code: (!code.is_empty()).then(|| code.to_owned()),
        message: crate::without_credentials(message),
        project,
    })
}

/// The project MSBuild names at the end of a line (`… [/w/src/App [test]/App.csproj]`), and the line before it: the
/// first ` [` opening an absolute path to a project or solution file that runs to the line's closing `]` without
/// closing a field before it (`] [` and another absolute path), so a bracketed path the message ends with
/// (`[/w/lib/A.dll]`) stays the message's, and brackets in the project's own path (`[/w/App [test]/App.csproj]`,
/// `[/w/App [/src/App.csproj]`, `[/w/Lib [test] [net8]/Lib.csproj]`) don't cut it short. A multi-targeted project's build context after it (`App.csproj::TargetFramework=net8.0`) isn't its path.
fn project_suffix(line: &str) -> Option<(&str, &str)> {
    let inner_end = line.strip_suffix(']')?.len();
    // The project's field opens at or after the last place a field closes and another absolute path opens (`] [/…`).
    let from = line[..inner_end]
        .rmatch_indices("] [")
        .find(|(end, _)| absolute(&line[end + 3..inner_end]))
        .map_or(0, |(end, _)| end + 1);
    line[from..].match_indices(" [").find_map(|(at, _)| {
        let at = from + at;
        let suffix = line.get(at + 2..inner_end)?;
        let project = suffix.split_once(BUILD_CONTEXT).map_or(suffix, |(project, _)| project);
        (absolute(project) && project_file(project)).then(|| (&line[..at], project))
    })
}

/// What separates a project's path from the global properties it was built with in MSBuild's suffix.
const BUILD_CONTEXT: &str = "::";

/// Whether `path` is absolute on any platform MSBuild runs on: `/…`, `\\server\…` or `C:\…`.
fn absolute(path: &str) -> bool {
    let bytes = path.as_bytes();
    path.starts_with('/')
        || path.starts_with(r"\\")
        || (bytes.len() > 2 && bytes[0].is_ascii_alphabetic() && bytes[1] == b':' && matches!(bytes[2], b'\\' | b'/'))
}

/// Whether `path` names a project (`.csproj`, `.vbproj`, `.fsproj`, `.proj`) or solution (`.sln`, `.slnx`, `.slnf`).
fn project_file(path: &str) -> bool {
    let path = path.to_ascii_lowercase();
    path.ends_with("proj") || [".sln", ".slnx", ".slnf"].iter().any(|extension| path.ends_with(extension))
}

/// Whether a diagnostic's origin is a tool rather than a file (`MSBUILD : error MSB1009`, `CSC : error CS0006`): it
/// has neither a directory nor an extension.
fn tool_origin(location: &str) -> bool {
    !location.contains(['/', '\\']) && Path::new(location).extension().is_none()
}

/// A location's path and, when it says them, line and column: `src/App.cs(12,7)`, `src/App.cs(12,7,12,20)`, `src/App.cs(12)`
/// or `src/App.csproj`.
fn location_parts(location: &str) -> (Option<String>, Option<u64>, Option<u64>) {
    if location.is_empty() {
        return (None, None, None);
    }
    let Some((path, numbers)) = location.strip_suffix(')').and_then(|rest| rest.rsplit_once('(')) else {
        return (Some(location.to_owned()), None, None);
    };
    let mut numbers = numbers.split(',').map(|number| number.trim().parse::<u64>().ok());
    match (numbers.next().flatten(), numbers.next().flatten()) {
        (Some(line), column) => (Some(path.to_owned()), Some(line), column),
        _ => (Some(location.to_owned()), None, None),
    }
}

/// Where a failed build's paths are made relative to: the project, else the repository.
struct Roots<'a> {
    project: &'a Path,
    repository: Option<&'a Path>,
}

impl Roots<'_> {
    /// `path` relative to the project directory, `/`-separated; one outside it, relative through the repository's root
    /// (`../shared/Common.cs`); one outside both, as it is.
    fn relative(&self, path: &str) -> String {
        let path = Path::new(path);
        if let Ok(inside) = path.strip_prefix(self.project) {
            return slashed(inside);
        }
        match self
            .repository
            .map(|repository| (path.strip_prefix(repository), self.project.strip_prefix(repository)))
        {
            Some((Ok(from_root), Ok(project))) => {
                let up = "../".repeat(project.components().count());
                format!("{up}{}", slashed(from_root))
            }
            _ => slashed(path),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Error, Roots, errors, parse};
    use std::path::Path;

    #[test]
    fn msbuild_error_lines_are_parsed_and_warnings_and_repeats_left_out() {
        let said = "\
/w/checkout/src/Engine/namespaces/VariableProvider.cs(54,34): error CS0103: The name 'SessionStateStrings' does not exist in the current context [/w/checkout/src/Engine/Engine.csproj]
/w/checkout/src/Engine/Old.cs(3,1): warning CS0168: The variable 'x' is declared but never used [/w/checkout/src/Engine/Engine.csproj]
/w/checkout/src/Engine/namespaces/VariableProvider.cs(54,34): error CS0103: The name 'SessionStateStrings' does not exist in the current context [/w/checkout/src/Engine/Engine.csproj]
/w/checkout/src/App/App.csproj : error NU1301: Unable to load the service index for source https://user:secret@feed.example/v3/index.json.
error MSB1009: Project file does not exist.
";
        let found = errors(said);
        assert_eq!(found.len(), 3);
        assert_eq!(
            found[0],
            Error {
                path: Some("/w/checkout/src/Engine/namespaces/VariableProvider.cs".into()),
                line: Some(54),
                column: Some(34),
                code: Some("CS0103".into()),
                message: "The name 'SessionStateStrings' does not exist in the current context".into(),
                project: Some("/w/checkout/src/Engine/Engine.csproj".into()),
            }
        );
        assert_eq!(
            (found[1].path.as_deref(), found[1].line),
            (Some("/w/checkout/src/App/App.csproj"), None)
        );
        assert!(!found[1].message.contains("secret"), "{}", found[1].message);
        assert_eq!((found[2].path.as_deref(), found[2].code.as_deref()), (None, Some("MSB1009")));
        assert_eq!(parse("Build FAILED."), None);
        assert_eq!(
            parse("App.csproj(8,5): warning : error: optional generator unavailable [App.csproj]"),
            None
        );
        // Brackets in the project's path or the message don't move the project suffix.
        let bracketed =
            parse("/w/src/App [test]/X.cs(1,2): error CS0103: The name 'a[0]' does not exist [/w/src/App [test]/App.csproj]").unwrap();
        assert_eq!(bracketed.project.as_deref(), Some("/w/src/App [test]/App.csproj"));
        assert_eq!(bracketed.message, "The name 'a[0]' does not exist");
        // A bracketed path the message ends with stays the message's.
        let referenced = parse("error MSB3245: Could not resolve the reference [/w/lib/A.dll] [/w/app/App.csproj]").unwrap();
        assert_eq!(referenced.project.as_deref(), Some("/w/app/App.csproj"));
        assert_eq!(referenced.message, "Could not resolve the reference [/w/lib/A.dll]");
        // A ` [` inside the project's path is the path's.
        let opened = parse("error MSB4018: Failed [/work/App [/src/App.csproj]").unwrap();
        assert_eq!(opened.project.as_deref(), Some("/work/App [/src/App.csproj"));
        assert_eq!(opened.message, "Failed");
        // Adjacent bracketed folders are the path's too.
        let adjacent = parse("error MSB4018: Failed [/w/Lib [test] [net8]/Lib.csproj]").unwrap();
        assert_eq!(adjacent.project.as_deref(), Some("/w/Lib [test] [net8]/Lib.csproj"));
        // A multi-targeted dependency's suffix names it with the target framework it was built for.
        let targeted = parse(
            "Lib.cs(3,1): error CS0246: The type 'Gen' could not be found [/w/src/Dependency/Dependency.csproj::TargetFramework=net8.0]",
        )
        .unwrap();
        assert_eq!(targeted.project.as_deref(), Some("/w/src/Dependency/Dependency.csproj"));
        assert_eq!(targeted.message, "The type 'Gen' could not be found");
        // A tool, not a file, is no location.
        for line in [
            "MSBUILD : error MSB1009: Project file does not exist.",
            "CSC : error CS0006: Metadata file 'x.dll' could not be found",
        ] {
            let parsed = parse(line).unwrap();
            assert_eq!((parsed.path, parsed.line), (None, None), "{line}");
        }
    }

    #[test]
    fn paths_are_made_relative_to_the_project_else_through_the_repository() {
        let roots = Roots {
            project: Path::new("/w/checkout/src/Engine"),
            repository: Some(Path::new("/w/checkout")),
        };
        assert_eq!(roots.relative("/w/checkout/src/Engine/namespaces/A.cs"), "namespaces/A.cs");
        assert_eq!(roots.relative("/w/checkout/shared/Common.cs"), "../../shared/Common.cs");
        assert_eq!(roots.relative("/elsewhere/B.cs"), "/elsewhere/B.cs");
    }
}
