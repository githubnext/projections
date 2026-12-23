//! Where a client configuration's server runs and whether what it runs is the project's own code: its working
//! directory, and its command and arguments read against the project's files.

use super::name_of;

/// A configuration's `cwd` as a project-relative directory (`""` or ending in `/`): `${workspaceFolder}/servers/notes`
/// or `servers/notes`. `None` for one outside the project or that only a person can resolve.
pub(super) fn working_directory(cwd: &str) -> Option<String> {
    let path = match cwd.strip_prefix("${workspaceFolder}") {
        Some(rest) => rest.trim_start_matches(['/', '\\']),
        None => cwd,
    };
    let path = path.trim_start_matches("./").trim_end_matches(['/', '\\']);
    if path.contains("${") || path.starts_with("..") || path.starts_with('/') || path.contains(':') {
        return None;
    }
    Some(if path.is_empty() { String::new() } else { format!("{path}/") })
}

/// What a file with one of these extensions holds is data or configuration a server reads, not code it runs.
const DATA_EXTENSIONS: [&str; 16] = [
    "json", "jsonc", "json5", "yaml", "yml", "toml", "ini", "env", "txt", "md", "csv", "xml", "lock", "db", "sqlite", "sql",
];

/// The toolchains that build and run a directory they're given: `go run ./cmd/server`, `dotnet run --project server`.
const DIRECTORY_RUNNERS: [&str; 2] = ["go", "dotnet"];

/// Whether a command's argument is the project's code it runs: a script (`server.mjs`, `bin/server`), or a directory a
/// toolchain builds. A configuration file or a directory given to someone else's server (`--config config.json`,
/// `./docs`) is what that server reads.
pub(super) fn runs_code(command: &str, part: &str, directory: &str, files: &[String]) -> bool {
    let path = part.rsplit(['/', '\\']).next().unwrap_or(part);
    let data = path
        .rsplit_once('.')
        .is_some_and(|(_, extension)| DATA_EXTENSIONS.contains(&extension.to_ascii_lowercase().as_str()));
    let file = names_a_file(part, directory, files);
    let runner = DIRECTORY_RUNNERS.contains(&name_of(command));
    names_a_path(part, directory, files) && !data && (file || runner)
}

/// Whether a command's part names a file of the project (not a directory), as [`names_a_path`] reads it.
fn names_a_file(part: &str, directory: &str, files: &[String]) -> bool {
    files.contains(&project_path(part, directory))
}

/// The project-relative path a command's part names, from where it runs (`directory`) or `${workspaceFolder}`.
fn project_path(part: &str, directory: &str) -> String {
    let (base, path) = match part.strip_prefix("${workspaceFolder}") {
        Some(rest) => ("", rest.trim_start_matches(['/', '\\'])),
        None => (directory, part),
    };
    format!("{base}{}", path.trim_start_matches("./"))
}

/// The project's script a `node` command runs: the first of its arguments that is code of the project
/// ([`runs_code`]), project-relative. `None` for another program.
pub(super) fn node_script(command: &str, arguments: &[&str], directory: &str, files: &[String]) -> Option<String> {
    if name_of(command) != "node" {
        return None;
    }
    arguments
        .iter()
        .find(|part| runs_code(command, part, directory, files))
        .map(|part| project_path(part, directory))
}

/// Whether a command's part names a file or directory of the project: `${workspaceFolder}/server.mjs`, or, from where it
/// runs (`directory`), `./cmd/server` or `dist/index.js`.
pub(super) fn names_a_path(part: &str, directory: &str, files: &[String]) -> bool {
    let (base, path) = match part.strip_prefix("${workspaceFolder}") {
        Some(rest) => ("", rest.trim_start_matches(['/', '\\'])),
        None => (directory, part),
    };
    let path = path.trim_start_matches("./").trim_end_matches('/');
    if path.is_empty() || path.starts_with('-') || path.contains("${") || path.starts_with("..") || path.starts_with('/') {
        return false;
    }
    let path = format!("{base}{path}");
    let inside = format!("{path}/");
    files.iter().any(|file| *file == path || file.starts_with(&inside))
}

/// Whether a command runs the project's own package with its toolchain, in the directory it runs in: `cargo run`,
/// `uv run`, `dotnet run`, or a script of the package.json there.
pub(super) fn runs_a_project(command: &str, arguments: &[&str], directory: &str, files: &[String]) -> bool {
    let has = |manifest: &str| files.iter().any(|file| *file == format!("{directory}{manifest}"));
    let first = arguments.first().copied();
    let project = |file: &String| {
        file.strip_prefix(directory)
            .is_some_and(|name| !name.contains('/') && name.ends_with(".csproj"))
    };
    match command {
        "cargo" => first == Some("run") && has("Cargo.toml"),
        "uv" => first == Some("run") && has("pyproject.toml"),
        "dotnet" => first == Some("run") && files.iter().any(project),
        "npm" | "pnpm" | "yarn" | "bun" => matches!(first, Some("run" | "start")) && has("package.json"),
        _ => false,
    }
}
