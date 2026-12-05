//! .NET proposals name a real project: `dotnet-public-api` once per `.csproj`; `dotnet-di` once per application
//! (`Program.cs` or `Startup.cs`) whose directory holds exactly one `.csproj` and that builds a host; and
//! `efcore-schema` once per project `dotnet ef` would start a `DbContext` from (see [`efcore_project`]). Each sets
//! `inputs.project` to it, rather than proposing the template's placeholder project, which no repository has.

use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::io::Read as _;
use std::path::Path;

/// The most of one file read for evidence of a host.
const MAX_FILE: u64 = 1024 * 1024;

/// Path segment words that mark a project as a test, fuzzing harness or benchmark: such a program exercises other
/// code rather than composing an application, even when it has a `Program.cs`.
const HARNESSES: [&str; 11] = [
    "test",
    "tests",
    "unittests",
    "integrationtests",
    "functionaltests",
    "fuzz",
    "fuzzer",
    "fuzzers",
    "fuzzing",
    "benchmark",
    "benchmarks",
];

/// What an entry point that builds a .NET generic host, web host or service collection says.
const HOST_SOURCE: [&str; 7] = [
    "HostBuilder",
    "Host.Create",
    "WebApplication",
    "WebHost",
    "ServiceCollection",
    "ConfigureServices",
    "UseStartup",
];

/// What a project that builds a host references: the web or worker SDK, or the hosting packages.
const HOST_PROJECT: [&str; 4] = [
    "Microsoft.NET.Sdk.Web",
    "Microsoft.NET.Sdk.Worker",
    "Microsoft.Extensions.Hosting",
    "Microsoft.AspNetCore",
];

/// The candidates of the .NET extractor `descriptor`, from the detected files `matched` (pattern, file) among
/// `files` in the project at `root`; `None` for any other extractor.
pub(super) fn candidates(
    root: &Path,
    descriptor: &Value,
    matched: &[(&str, &String)],
    files: &[String],
    authored: &[&Value],
) -> Option<Vec<Value>> {
    let mut seen = std::collections::BTreeSet::new();
    let projects: Vec<(&str, &String)> = match descriptor["id"].as_str()? {
        "dotnet-public-api" => matched.to_vec(),
        "dotnet-di" => matched
            .iter()
            .filter_map(|(pattern, file)| Some((*pattern, file, project_beside(file, files)?)))
            .filter(|(_, file, project)| !harness(project) && builds_host(root, file, project))
            .map(|(pattern, _, project)| (pattern, project))
            .filter(|(_, project)| seen.insert(*project))
            .collect(),
        "efcore-schema" => return Some(efcore_candidates(root, descriptor, matched, files, authored)),
        _ => return None,
    };
    let mut found = super::per_file(descriptor, "project", &projects, authored);
    // Each reads its project's directory, which a sweep's pre-signal counts the changes to.
    for candidate in &mut found {
        let file = candidate["basis"]["file"].as_str().unwrap_or_default();
        candidate["basis"]["project"] = serde_json::json!(file.rsplit_once('/').map_or("", |(directory, _)| directory));
    }
    Some(found)
}

/// `efcore-schema` proposals, one per project [`efcore_project`] chooses for the contexts in `matched`, with
/// configuration needs: when that project is only the class library holding a context, and when several contexts are
/// extracted from it (`inputs.context` then names one).
fn efcore_candidates(root: &Path, descriptor: &Value, matched: &[(&str, &String)], files: &[String], authored: &[&Value]) -> Vec<Value> {
    let project_root = crate::project::directory(root);
    let projects = Projects::read(&project_root, files);
    let factories = factories(&project_root, files);
    // Each context, by its declaring project, under the pattern that found it first.
    let mut contexts: Vec<(&str, &String, String)> = Vec::new();
    for (pattern, file) in matched {
        let Some(library) = project_above(file, files).filter(|library| !harness(library)) else {
            continue;
        };
        let mut names = read(&project_root.join(file.as_str()))
            .map(|text| super::efcore::context_names(&text))
            .unwrap_or_default();
        if names.is_empty() {
            // Unreadable now: the file's stem names its context.
            let name = file.rsplit('/').next().unwrap_or(file);
            names.push(name.split_once('.').map_or(name, |(stem, _)| stem).to_owned());
        }
        for name in names {
            if !contexts
                .iter()
                .any(|(_, known, known_name)| *known == library && *known_name == name)
            {
                contexts.push((*pattern, library, name));
            }
        }
    }
    // The contexts each chosen project extracts, and those it extracts only as their class library.
    let mut chosen: Vec<(&str, &String, Vec<String>, Vec<String>)> = Vec::new();
    // The class library holding each chosen project's first context, whose model a change to it moves.
    let mut libraries: Vec<&String> = Vec::new();
    for (pattern, library, name) in contexts {
        let (project, fallback) = efcore_project(library, &name, &factories, &projects, files);
        let Some(project) = files.iter().find(|candidate| candidate.as_str() == project) else {
            continue;
        };
        let index = match chosen.iter().position(|(_, known, _, _)| *known == project) {
            Some(index) => index,
            None => {
                chosen.push((pattern, project, Vec::new(), Vec::new()));
                libraries.push(library);
                chosen.len() - 1
            }
        };
        let (_, _, names, fallen) = &mut chosen[index];
        if fallback {
            fallen.push(name.clone());
        }
        names.push(name);
    }
    let projects: Vec<(&str, &String)> = chosen.iter().map(|(pattern, project, _, _)| (*pattern, *project)).collect();
    let mut found = super::per_file(descriptor, "project", &projects, authored);
    for ((candidate, (_, project, names, fallen)), library) in found.iter_mut().zip(&chosen).zip(&libraries) {
        // A sweep's pre-signal counts the changes to the library, where the model is, not the startup project.
        candidate["basis"]["project"] = json!(library.rsplit_once('/').map_or("", |(directory, _)| directory));
        let mut needs = Vec::new();
        if let Some(first) = fallen.first() {
            needs.push(json!({"kind": "configuration", "message": format!(
                "{project} is a class library, which EF Core's design-time tools can't create {} from: set inputs.project to the application that registers it, or add an IDesignTimeDbContextFactory<{first}> to a project that references this one",
                fallen.join(", ")
            )}));
        }
        if names.len() > 1 {
            needs.push(json!({"kind": "configuration", "message": format!(
                "{project} has several contexts ({}): set inputs.context to the one to extract",
                names.join(", ")
            )}));
        }
        if !needs.is_empty() {
            candidate["needs"] = json!(needs);
        }
    }
    found
}

/// The project to extract the context `name`, declared in the class library `library`, from, as `dotnet ef` needs
/// one, and whether that is only `library` itself: a project holding an `IDesignTimeDbContextFactory` for it, `library`
/// or one that references it (`dotnet ef` creates the context through it first, without starting anything); else the
/// startup project, an executable that references `library`, directly or through other projects, nearest first
/// (`library` itself when it is one); else `library`, which has neither the runtime dependencies nor the host a
/// context's options come from.
fn efcore_project<'a>(
    library: &'a str,
    name: &str,
    factories: &[(String, &'a str)],
    projects: &Projects<'a>,
    files: &'a [String],
) -> (&'a str, bool) {
    let dependents: BTreeSet<&'a str> = projects.levels(library).into_iter().flatten().collect();
    let factory = factories
        .iter()
        .filter(|(created, _)| created == name)
        .filter_map(|(_, file)| project_above(file, files).map(String::as_str))
        .filter(|project| !harness(project) && dependents.contains(project))
        .min();
    match factory.or_else(|| projects.startup(library)) {
        Some(project) => (project, false),
        None => (library, true),
    }
}

/// Each design-time factory among the C# `files` of the project at `project_root`: the context it creates, and its file.
fn factories<'a>(project_root: &Path, files: &'a [String]) -> Vec<(String, &'a str)> {
    files
        .iter()
        .filter(|file| file.ends_with(".cs"))
        .filter_map(|file| Some((read(&project_root.join(file.as_str()))?, file)))
        .flat_map(|(text, file)| {
            super::efcore::factory_contexts(&text)
                .into_iter()
                .map(move |name| (name, file.as_str()))
        })
        .collect()
}

/// The repository's `.csproj` projects: which are executables, and which projects reference each one directly.
struct Projects<'a> {
    executables: BTreeSet<&'a str>,
    referenced_by: BTreeMap<String, BTreeSet<&'a str>>,
}

impl<'a> Projects<'a> {
    fn read(project_root: &Path, files: &'a [String]) -> Self {
        let comment = regex::Regex::new(r"(?s)<!--.*?-->").expect("valid pattern");
        let reference = regex::Regex::new(r#"<ProjectReference\s[^>]*?\bInclude\s*=\s*["']([^"']+)["']"#).expect("valid pattern");
        let mut executables = BTreeSet::new();
        let mut referenced_by: BTreeMap<String, BTreeSet<&'a str>> = BTreeMap::new();
        for project in files.iter().filter(|file| file.ends_with(".csproj")) {
            let Some(text) = read(&project_root.join(project.as_str())) else {
                continue;
            };
            let text = comment.replace_all(&text, "");
            if executable(&text) && !harness(project) {
                executables.insert(project.as_str());
            }
            for captures in reference.captures_iter(&text) {
                if let Some(target) = resolve(directory(project), &captures[1]) {
                    referenced_by.entry(target).or_default().insert(project.as_str());
                }
            }
        }
        Self {
            executables,
            referenced_by,
        }
    }

    /// `library`, then the projects that reference it directly, then those that reference them, and so on: each level
    /// in path order.
    fn levels(&self, library: &'a str) -> Vec<Vec<&'a str>> {
        let mut visited = BTreeSet::from([library]);
        let mut levels = vec![vec![library]];
        loop {
            let mut next: Vec<&'a str> = levels
                .last()
                .into_iter()
                .flatten()
                .flat_map(|project| self.referenced_by.get(*project).into_iter().flatten().copied())
                .filter(|project| visited.insert(*project))
                .collect();
            if next.is_empty() {
                return levels;
            }
            next.sort_unstable();
            levels.push(next);
        }
    }

    /// The executable nearest `library` among it and the projects that reference it, directly or through others;
    /// the first by path of the nearest.
    fn startup(&self, library: &'a str) -> Option<&'a str> {
        self.levels(library)
            .into_iter()
            .find_map(|level| level.into_iter().find(|project| self.executables.contains(project)))
    }
}

/// Whether a `.csproj` builds an executable: the web or worker SDK, or an `Exe` or `WinExe` output type.
fn executable(text: &str) -> bool {
    static OUTPUT: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"(?i)<OutputType>\s*(?:Win)?Exe\s*</OutputType>").expect("valid pattern"));
    let lowercase = text.to_ascii_lowercase();
    ["microsoft.net.sdk.web", "microsoft.net.sdk.worker"]
        .iter()
        .any(|sdk| lowercase.contains(sdk))
        || OUTPUT.is_match(text)
}

/// A project reference's `include`, relative to the referencing project's `directory`, as a repository-relative path;
/// `None` for one that uses MSBuild properties or leaves the repository.
fn resolve(directory: &str, include: &str) -> Option<String> {
    if include.contains("$(") {
        return None;
    }
    let mut parts: Vec<&str> = directory.split('/').filter(|part| !part.is_empty()).collect();
    for part in include.trim().split(['/', '\\']) {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            part => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The directory of a repository-relative path; `""` at the top.
fn directory(file: &str) -> &str {
    file.rsplit_once('/').map_or("", |(directory, _)| directory)
}

/// The one `.csproj` in `directory`: `Err` when there are several, `Ok(None)` when there is none.
fn project_in<'a>(directory: &str, files: &'a [String]) -> Result<Option<&'a String>, ()> {
    let mut projects = files
        .iter()
        .filter(|candidate| candidate.ends_with(".csproj") && self::directory(candidate) == directory);
    match (projects.next(), projects.next()) {
        (Some(_), Some(_)) => Err(()),
        (project, _) => Ok(project),
    }
}

/// The one `.csproj` in `file`'s directory, if there is exactly one.
fn project_beside<'a>(file: &str, files: &'a [String]) -> Option<&'a String> {
    project_in(directory(file), files).ok().flatten()
}

/// The project `file` belongs to: the one `.csproj` in the nearest directory above it that has any, unless that
/// directory has several.
fn project_above<'a>(file: &str, files: &'a [String]) -> Option<&'a String> {
    let mut current = directory(file);
    loop {
        if let Some(project) = project_in(current, files).ok()? {
            return Some(project);
        }
        if current.is_empty() {
            return None;
        }
        current = directory(current);
    }
}

/// Whether a project is a test, fuzzing harness or benchmark, by the words of its directories and name.
fn harness(project: &str) -> bool {
    let project = project.strip_suffix(".csproj").unwrap_or(project);
    project
        .split(['/', '.', '-', '_'])
        .flat_map(words)
        .any(|word| HARNESSES.contains(&word.to_ascii_lowercase().as_str()))
}

/// The words of a PascalCase or camelCase name: `ApiTests` is `Api` and `Tests`, `HTTPFuzz` is `HTTP` and `Fuzz`.
fn words(name: &str) -> Vec<&str> {
    let characters: Vec<(usize, char)> = name.char_indices().collect();
    let mut words = vec![];
    let mut start = 0;
    for (index, &(at, character)) in characters.iter().enumerate().skip(1) {
        let previous = characters[index - 1].1;
        let next = characters.get(index + 1).map(|(_, next)| *next);
        let boundary = character.is_uppercase()
            && (previous.is_lowercase() || previous.is_ascii_digit() || (previous.is_uppercase() && next.is_some_and(char::is_lowercase)));
        if boundary {
            words.push(&name[start..at]);
            start = at;
        }
    }
    words.push(&name[start..]);
    words
}

/// Whether the entry point `file` builds a host or service collection, or its `project` references what one needs
/// (both relative to the project in the repository at `root`).
fn builds_host(root: &Path, file: &str, project: &str) -> bool {
    let project_root = crate::project::directory(root);
    let says = |path: &str, words: &[&str]| read(&project_root.join(path)).is_some_and(|text| words.iter().any(|word| text.contains(word)));
    says(file, &HOST_SOURCE) || says(project, &HOST_PROJECT)
}

fn read(path: &Path) -> Option<String> {
    let mut text = String::new();
    std::fs::File::open(path).ok()?.take(MAX_FILE).read_to_string(&mut text).ok()?;
    Some(text)
}

#[cfg(test)]
mod tests {
    use super::candidates;
    use serde_json::json;

    fn descriptor(id: &str) -> serde_json::Value {
        json!({"id": id, "title": id, "template": {"id": id, "extractor": id, "renderer": "api", "inputs": {"project": "src/App/App.csproj"}}})
    }

    /// A repository holding `files` (path, contents), and their paths.
    fn repository(files: &[(&str, &str)]) -> (tempfile::TempDir, Vec<String>) {
        let root = tempfile::tempdir().unwrap();
        for (path, contents) in files {
            let file = root.path().join(path);
            std::fs::create_dir_all(file.parent().unwrap()).unwrap();
            std::fs::write(file, contents).unwrap();
        }
        (root, files.iter().map(|(path, _)| (*path).to_owned()).collect())
    }

    fn projects(candidates: &[serde_json::Value]) -> Vec<&str> {
        candidates
            .iter()
            .map(|candidate| candidate["definition"]["inputs"]["project"].as_str().unwrap())
            .collect()
    }

    #[test]
    fn dotnet_proposals_name_the_projects_the_repository_has() {
        let (root, files) = repository(&[
            ("src/Api/Api.csproj", "<Project Sdk=\"Microsoft.NET.Sdk.Web\" />"),
            ("src/Api/Program.cs", "var builder = WebApplication.CreateBuilder(args);"),
            ("tools/Stub/Program.cs", "Console.WriteLine();"),
            ("src/Lib/Lib.csproj", "<Project />"),
            (
                "src/Api/Startup.cs",
                "class Startup { void ConfigureServices(IServiceCollection services) {} }",
            ),
        ]);
        let matched = |names: &[usize]| names.iter().map(|index| ("**/*", &files[*index])).collect::<Vec<_>>();
        let api = candidates(root.path(), &descriptor("dotnet-public-api"), &matched(&[0, 3]), &files, &[]).unwrap();
        assert_eq!(projects(&api), ["src/Api/Api.csproj", "src/Lib/Lib.csproj"]);
        assert_eq!(api[0]["basis"]["project"], "src/Api");
        // An application without a project beside it (a stub, or an F# one) proposes nothing.
        let di = candidates(root.path(), &descriptor("dotnet-di"), &matched(&[1, 2, 4]), &files, &[]).unwrap();
        assert_eq!(di.len(), 1);
        assert_eq!(di[0]["definition"]["inputs"]["project"], "src/Api/Api.csproj");
        assert_eq!(di[0]["id"], "dotnet-di-api");
        assert!(candidates(root.path(), &descriptor("prisma-schema"), &[], &files, &[]).is_none());
        // Projects sharing a name each get their own ID.
        let files: Vec<String> = ["a/App.csproj", "b/App.csproj", "c/App.csproj"].map(str::to_owned).to_vec();
        let same: Vec<_> = files.iter().map(|file| ("**/*.csproj", file)).collect();
        let ids: Vec<_> = candidates(root.path(), &descriptor("dotnet-public-api"), &same, &files, &[])
            .unwrap()
            .iter()
            .map(|candidate| candidate["id"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(
            ids,
            [
                "dotnet-public-api-app",
                "dotnet-public-api-app-csproj",
                "dotnet-public-api-c-app-csproj"
            ]
        );
    }

    #[test]
    fn dotnet_di_is_proposed_only_for_programs_that_build_a_host() {
        let (root, files) = repository(&[
            // A worker whose project references hosting, though its Program.cs only calls into it.
            (
                "src/Worker/Worker.csproj",
                "<PackageReference Include=\"Microsoft.Extensions.Hosting\" />",
            ),
            ("src/Worker/Program.cs", "await App.Run(args);"),
            // A console tool that builds no host.
            ("src/Cli/Cli.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />"),
            ("src/Cli/Program.cs", "Console.WriteLine(args[0]);"),
            // A SharpFuzz harness, and a benchmark and a test project that do build hosts: they exercise other code.
            ("fuzz/Api.Fuzz/Api.Fuzz.csproj", "<PackageReference Include=\"SharpFuzz\" />"),
            ("fuzz/Api.Fuzz/Program.cs", "Fuzzer.OutOfProcess.Run(stream => Parse(stream));"),
            (
                "perf/Api.Benchmarks/Api.Benchmarks.csproj",
                "<Project Sdk=\"Microsoft.NET.Sdk.Web\" />",
            ),
            ("perf/Api.Benchmarks/Program.cs", "Host.CreateDefaultBuilder(args);"),
            ("src/Api.Tests/Api.Tests.csproj", "<Project Sdk=\"Microsoft.NET.Sdk.Web\" />"),
            ("src/Api.Tests/Program.cs", "new ServiceCollection();"),
            // Words run together in PascalCase are words too.
            ("src/ApiTests/ApiTests.csproj", "<Project Sdk=\"Microsoft.NET.Sdk.Web\" />"),
            ("src/ApiTests/Program.cs", "new ServiceCollection();"),
            ("src/HTTPFuzz/HTTPFuzz.csproj", "<Project Sdk=\"Microsoft.NET.Sdk.Web\" />"),
            ("src/HTTPFuzz/Program.cs", "new ServiceCollection();"),
            // A word that merely contains one isn't one.
            ("src/Contest/Contest.csproj", "<Project Sdk=\"Microsoft.NET.Sdk.Web\" />"),
            ("src/Contest/Program.cs", "new ServiceCollection();"),
        ]);
        let programs: Vec<_> = files
            .iter()
            .filter(|file| file.ends_with("Program.cs"))
            .map(|file| ("**/Program.cs", file))
            .collect();
        let di = candidates(root.path(), &descriptor("dotnet-di"), &programs, &files, &[]).unwrap();
        assert_eq!(projects(&di), ["src/Worker/Worker.csproj", "src/Contest/Contest.csproj"]);
    }

    #[test]
    fn efcore_schema_names_the_project_that_holds_the_context() {
        let (root, files) = repository(&[
            ("src/Data/Data.csproj", ""),
            ("src/Data/Contexts/ShopDbContext.cs", ""),
            ("src/Data/AuditDbContext.cs", ""),
            ("Loose/OrphanDbContext.cs", ""),
            ("src/Two/A.csproj", ""),
            ("src/Two/B.csproj", ""),
            ("src/Two/TwoDbContext.cs", ""),
        ]);
        let contexts: Vec<_> = files
            .iter()
            .filter(|file| file.ends_with("DbContext.cs"))
            .map(|file| ("**/*DbContext.cs", file))
            .collect();
        let schema = candidates(root.path(), &descriptor("efcore-schema"), &contexts, &files, &[]).unwrap();
        // One proposal per project, never the template's placeholder; a context outside any project, or in a directory
        // with several, proposes nothing.
        assert_eq!(projects(&schema), ["src/Data/Data.csproj"]);
    }

    #[test]
    fn efcore_schema_starts_from_a_design_time_factory_else_the_startup_project_else_the_library() {
        let library = ("src/Data/Data.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />");
        let context = (
            "src/Data/ShopDb.cs",
            "public class ShopDb(DbContextOptions<ShopDb> options) : DbContext(options) {}",
        );
        let audit = ("src/Data/AuditDb.cs", "public class AuditDb : DbContext {}");
        let api = (
            "src/Api/Api.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk.Web\"><ItemGroup><ProjectReference Include=\"..\\Services\\Services.csproj\" /></ItemGroup></Project>",
        );
        let services = (
            "src/Services/Services.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><ProjectReference Include=\"../Data/Data.csproj\" /></ItemGroup></Project>",
        );
        let tool = (
            "tools/Seed/Seed.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><PropertyGroup><OutputType>\n      Exe\n    </OutputType></PropertyGroup><ItemGroup><ProjectReference Include=\"../../src/Data/Data.csproj\" /></ItemGroup></Project>",
        );
        // A test project that references the library directly and runs as a web app exercises it; it never starts it.
        let tests = (
            "src/Data.Tests/Data.Tests.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk.Web\"><ItemGroup><ProjectReference Include=\"..\\Data\\Data.csproj\" /></ItemGroup></Project>",
        );
        let migrations = (
            "src/Migrations/Migrations.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><ProjectReference Include=\"../Data/Data.csproj\" /></ItemGroup></Project>",
        );
        let factory = (
            "src/Migrations/ShopDbFactory.cs",
            "public class ShopDbFactory : IDesignTimeDbContextFactory<ShopDb> { public ShopDb CreateDbContext(string[] args) => new(Options()); }",
        );
        // A factory for another project's context of the same name, in a project that doesn't reference this library.
        let other = ("other/Other.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />");
        let other_factory = (
            "other/OtherFactory.cs",
            "public class OtherFactory : IDesignTimeDbContextFactory<ShopDb> {}",
        );
        let propose = |entries: &[(&str, &str)]| {
            let (root, files) = repository(entries);
            let contexts: Vec<_> = files
                .iter()
                .filter(|file| file.ends_with("Db.cs"))
                .map(|file| ("**/*.cs", file))
                .collect();
            candidates(root.path(), &descriptor("efcore-schema"), &contexts, &files, &[]).unwrap()
        };
        let one = |entries: &[(&str, &str)]| {
            let found = propose(entries);
            assert_eq!(found.len(), 1, "{found:?}");
            found[0].clone()
        };
        // A design-time factory for the context, in a project that references its library, wins.
        let found = one(&[
            library,
            context,
            api,
            services,
            tool,
            tests,
            migrations,
            factory,
            other,
            other_factory,
        ]);
        assert_eq!(found["definition"]["inputs"]["project"], "src/Migrations/Migrations.csproj");
        assert!(found.get("needs").is_none(), "{found}");
        // A sweep ranks it by changes to the library holding the context, where its model is.
        assert_eq!(found["basis"]["project"], "src/Data");
        // Else the nearest executable that references the library: the seeding tool directly, before the API through
        // its services; the test project never, nor the unrelated factory.
        let found = one(&[library, context, api, services, tool, tests, other, other_factory]);
        assert_eq!(found["definition"]["inputs"]["project"], "tools/Seed/Seed.csproj");
        let found = one(&[library, context, api, services, tests]);
        assert_eq!(found["definition"]["inputs"]["project"], "src/Api/Api.csproj");
        // A context in the application itself is extracted from there.
        let found = one(&[("src/Data/Data.csproj", "<Project Sdk=\"Microsoft.NET.Sdk.Web\" />"), context]);
        assert_eq!(found["definition"]["inputs"]["project"], "src/Data/Data.csproj");
        assert!(found.get("needs").is_none(), "{found}");
        // Else the library, saying what it needs.
        let found = one(&[library, context, tests]);
        assert_eq!(found["definition"]["inputs"]["project"], "src/Data/Data.csproj");
        assert_eq!(found["needs"][0]["kind"], "configuration");
        let message = found["needs"][0]["message"].as_str().unwrap();
        assert!(
            message.contains("class library") && message.contains("IDesignTimeDbContextFactory<ShopDb>"),
            "{message}"
        );
        // Several contexts extracted from one project need inputs.context to name one.
        let found = one(&[library, context, audit, api, services]);
        assert_eq!(found["definition"]["inputs"]["project"], "src/Api/Api.csproj");
        let message = found["needs"][0]["message"].as_str().unwrap();
        assert!(
            message.contains("several contexts (ShopDb, AuditDb)") && message.contains("inputs.context"),
            "{message}"
        );
        // Each context is placed by itself: one with a factory, the other with the startup project.
        assert_eq!(
            projects(&propose(&[library, context, audit, api, services, migrations, factory])),
            ["src/Migrations/Migrations.csproj", "src/Api/Api.csproj"]
        );
    }
}
