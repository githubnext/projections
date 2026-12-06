//! Where `efcore-schema` reads each EF Core context's model from, as `dotnet ef` would: the project holding a
//! design-time factory for it, else the startup project that references its class library, else the library.

use super::super::efcore::{Connection, Read, SecretsId, Source};
use super::{directory, harness, project_above, read};
use serde_json::{Value, json};
use std::collections::{BTreeMap, BTreeSet};
use std::path::Path;

/// `efcore-schema` proposals, one per project [`efcore_project`] chooses for the contexts in `matched`, with
/// configuration needs: when that project is only the class library holding a context, and when several contexts are
/// extracted from it (`inputs.context` then names one).
pub(super) fn candidates(
    root: &Path,
    descriptor: &Value,
    matched: &[(&str, &String)],
    files: &[String],
    authored: &[&Value],
) -> Vec<Value> {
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
            .map(|text| super::super::efcore::context_names(&text))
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
    // For each chosen project, the factories it creates a context through that read a connection string.
    let mut connections: Vec<Vec<String>> = Vec::new();
    // The class library holding each chosen project's first context, whose model a change to it moves.
    let mut libraries: Vec<&String> = Vec::new();
    for (pattern, library, name) in contexts {
        let (project, fallback, factory) = efcore_project(library, &name, &factories, &projects, files);
        let Some(project) = files.iter().find(|candidate| candidate.as_str() == project) else {
            continue;
        };
        let index = match chosen.iter().position(|(_, known, _, _)| *known == project) {
            Some(index) => index,
            None => {
                chosen.push((pattern, project, Vec::new(), Vec::new()));
                libraries.push(library);
                connections.push(Vec::new());
                chosen.len() - 1
            }
        };
        let message = factory.and_then(|(file, connection)| need(file, project, &name, connection));
        if let Some(message) = message
            && !connections[index].contains(&message)
        {
            connections[index].push(message);
        }
        let (_, _, names, fallen) = &mut chosen[index];
        if fallback {
            fallen.push(name.clone());
        }
        names.push(name);
    }
    let projects: Vec<(&str, &String)> = chosen.iter().map(|(pattern, project, _, _)| (*pattern, *project)).collect();
    let mut found = super::super::per_file(descriptor, "project", &projects, authored);
    for (((candidate, (_, project, names, fallen)), library), connections) in
        found.iter_mut().zip(&chosen).zip(&libraries).zip(&connections)
    {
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
        needs.extend(
            connections
                .iter()
                .map(|message| json!({"kind": "configuration", "message": message})),
        );
        if !needs.is_empty() {
            candidate["needs"] = json!(needs);
        }
    }
    found
}

/// What the factory in `file`, in `project`, needs to create the context `name`, as a configuration need, when it needs
/// something extraction doesn't provide: how to set the connection string it reads depends on where it reads it from.
fn need(file: &str, project: &str, name: &str, connection: &Connection) -> Option<String> {
    let sqlite = format!("add an IDesignTimeDbContextFactory<{name}> that uses SQLite");
    match connection {
        Connection::Read(read) => Some(match set(read, project) {
            Some(set) => format!(
                "{file} creates {name} with a connection string it reads from {}, which extraction doesn't set: {set}, or {sqlite}",
                from(read)
            ),
            None if read.source == Source::Arguments && read.from.is_some() => format!(
                "{file} creates {name} with a connection string it reads from {}, which only its command-line arguments set, and extraction passes it none: {sqlite}",
                from(read)
            ),
            None if read.source == Source::Arguments => format!(
                "{file} creates {name} with a connection string it reads from its arguments, which extraction passes it none of: {sqlite}"
            ),
            None => format!(
                "{file} creates {name} with a connection string it reads from {}, which extraction doesn't set: {sqlite}",
                from(read)
            ),
        }),
        Connection::Server(read) => {
            let reads = read
                .as_ref()
                .map(|read| format!(" with the connection string it reads from {}", from(read)))
                .unwrap_or_default();
            let set = read
                .as_ref()
                .and_then(|read| set(read, project))
                .map(|set| format!("run the server and {set}, "))
                .unwrap_or_default();
            Some(format!(
                "{file} creates {name} with ServerVersion.AutoDetect, which connects to a live MySQL server{reads} to ask its version, so it needs that server running, not just a connection string: {set}pass a fixed ServerVersion instead of AutoDetect, or {sqlite}"
            ))
        }
        Connection::NonRelational => Some(format!(
            "{file} creates {name} with EF Core's in-memory or Cosmos DB provider, which has no relational model to read: add an IDesignTimeDbContextFactory<{name}> that uses a relational provider such as SQLite"
        )),
        Connection::Local | Connection::Unread => None,
    }
}

/// Where `read` reads its connection string from, in words.
fn from(read: &Read) -> &str {
    read.from.as_deref().unwrap_or(match read.source {
        Source::Environment(_) => "its configuration or the environment",
        Source::UserSecrets { .. } => "its configuration or user secrets",
        Source::Arguments => "its arguments",
        Source::Unknown => "its configuration",
    })
}

/// How to set the connection string `read` reads, by its source, for a factory in `project`: none when only its
/// arguments can, which extraction passes none of, or when the code doesn't show what does.
fn set(read: &Read, project: &str) -> Option<String> {
    match &read.source {
        Source::Environment(Some(variable)) => Some(format!("list {variable} in execution.environment")),
        Source::Environment(None) => Some("list the environment variable that sets it in execution.environment".to_owned()),
        Source::UserSecrets { id, key } => {
            let (secrets, option) = match id {
                SecretsId::Named(id) => (format!("the user secrets {id}"), format!("--id {id}")),
                SecretsId::Assembly => (format!("{project}'s user secrets"), format!("--project {project}")),
                SecretsId::OfType(name) => (
                    format!("the user secrets of the project that declares {name}"),
                    "--id <its UserSecretsId>".to_owned(),
                ),
                SecretsId::Unknown => ("the user secrets it names".to_owned(), "--id <its id>".to_owned()),
            };
            Some(format!(
                "set {} in {secrets} (dotnet user-secrets set \"{}\" \"<connection string>\" {option}) and grant HOME (APPDATA on Windows), where they are read from, in execution.environment",
                key.as_deref().unwrap_or("the key it reads"),
                key.as_deref().unwrap_or("<key>"),
            ))
        }
        Source::Arguments | Source::Unknown => None,
    }
}

/// The project to extract the context `name`, declared in the class library `library`, from, as `dotnet ef` needs
/// one, and whether that is only `library` itself: a project holding an `IDesignTimeDbContextFactory` for it, `library`
/// or one that references it (`dotnet ef` creates the context through it first, without starting anything); else the
/// startup project, an executable that references `library`, directly or through other projects, nearest first
/// (`library` itself when it is one); else `library`, which has neither the runtime dependencies nor the host a
/// context's options come from. Of several factories, the one that needs no database server wins (SQLite), then one
/// that reads no connection string, which extraction never provides, then one that does, then one that connects to a
/// live server (`ServerVersion.AutoDetect`), and last one whose provider has no relational model (in-memory or Cosmos
/// DB); then the nearest
/// to `library`, and only then the first by path. The factory chosen comes with its file and what it needs.
fn efcore_project<'a>(
    library: &'a str,
    name: &str,
    factories: &'a [(String, &'a str, Connection)],
    projects: &Projects<'a>,
    files: &'a [String],
) -> (&'a str, bool, Option<(&'a str, &'a Connection)>) {
    let levels = projects.levels(library);
    let factory = factories
        .iter()
        .filter(|(created, _, _)| created == name)
        .filter_map(|(_, file, connection)| {
            let project = project_above(file, files)?.as_str();
            let distance = levels.iter().position(|level| level.contains(&project))?;
            (!harness(project)).then_some((connection.rank(), distance, project, *file, connection))
        })
        .min_by(|a, b| (a.0, a.1, a.2, a.3).cmp(&(b.0, b.1, b.2, b.3)));
    if let Some((_, _, project, file, connection)) = factory {
        return (project, false, Some((file, connection)));
    }
    match projects.startup(library) {
        Some(project) => (project, false, None),
        None => (library, true, None),
    }
}

/// Each design-time factory among the C# `files` of the project at `project_root`: the context it creates, its file,
/// and what it needs to create it.
fn factories<'a>(project_root: &Path, files: &'a [String]) -> Vec<(String, &'a str, Connection)> {
    files
        .iter()
        .filter(|file| file.ends_with(".cs"))
        .filter_map(|file| Some((read(&project_root.join(file.as_str()))?, file)))
        .flat_map(|(text, file)| {
            super::super::efcore::factories(&text)
                .into_iter()
                .map(move |(name, connection)| (name, file.as_str(), connection))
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

#[cfg(test)]
mod tests {
    use super::super::candidates;
    use super::super::tests::{descriptor, projects, repository};
    use serde_json::json;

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

    #[test]
    fn efcore_schema_prefers_the_design_time_factory_that_needs_no_database_server() {
        let library = ("src/Data/Data.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />");
        let context = (
            "src/Data/ShopDb.cs",
            "public class ShopDb(DbContextOptions<ShopDb> options) : DbContext(options) {}",
        );
        // One migrations project per provider, each referencing the library and holding a factory for its context.
        let migrations = |provider: &'static str| {
            (
                Box::leak(format!("util/{provider}Migrations/{provider}Migrations.csproj").into_boxed_str()) as &str,
                "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><ProjectReference Include=\"../../src/Data/Data.csproj\" /></ItemGroup></Project>",
            )
        };
        let factory = |provider: &'static str, body: &'static str| {
            (
                Box::leak(format!("util/{provider}Migrations/Factories.cs").into_boxed_str()) as &str,
                Box::leak(
                    format!("public class ShopDbFactory : IDesignTimeDbContextFactory<ShopDb>\n{{\n    public ShopDb CreateDbContext(string[] args)\n    {{\n{body}\n    }}\n}}\n")
                        .into_boxed_str(),
                ) as &str,
            )
        };
        // Throws without a connection string, which extraction never provides.
        let mysql = factory(
            "MySql",
            "        var connection = settings.MySql.ConnectionString ?? throw new Exception(\"No MySql connection string found.\");\n        return new(new DbContextOptionsBuilder<ShopDb>().UseMySql(connection).Options);",
        );
        let postgres = factory(
            "Postgres",
            "        var configuration = new ConfigurationBuilder().AddEnvironmentVariables().Build();\n        return new(new DbContextOptionsBuilder<ShopDb>().UseNpgsql(configuration.GetConnectionString(\"Postgres\")).Options);",
        );
        // Reads one too, but falls back to an in-memory database.
        let sqlite = factory(
            "Sqlite",
            "        var connection = settings.Sqlite?.ConnectionString ?? \"Data Source=:memory:\";\n        return new(new DbContextOptionsBuilder<ShopDb>().UseSqlite(connection).Options);",
        );
        // Names its server in the code: reading the model never connects to it.
        let sqlserver = factory(
            "SqlServer",
            "        return new(new DbContextOptionsBuilder<ShopDb>().UseSqlServer(\"Server=(localdb)\\\\mssqllocaldb\").Options);",
        );
        let propose = |entries: &[(&str, &str)]| {
            let (root, files) = repository(entries);
            let contexts: Vec<_> = files
                .iter()
                .filter(|file| file.ends_with("Db.cs"))
                .map(|file| ("**/*.cs", file))
                .collect();
            let found = candidates(root.path(), &descriptor("efcore-schema"), &contexts, &files, &[]).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            found[0].clone()
        };
        let all = [
            library,
            context,
            migrations("MySql"),
            mysql,
            migrations("Postgres"),
            postgres,
            migrations("Sqlite"),
            sqlite,
            migrations("SqlServer"),
            sqlserver,
        ];
        // SQLite, though it comes last of the four by path.
        let found = propose(&all);
        assert_eq!(
            found["definition"]["inputs"]["project"],
            "util/SqliteMigrations/SqliteMigrations.csproj"
        );
        assert!(found.get("needs").is_none(), "{found}");
        // Without it, the factory that reads no connection string.
        let found = propose(&[all[0], all[1], all[2], all[3], all[4], all[5], all[8], all[9]]);
        assert_eq!(
            found["definition"]["inputs"]["project"],
            "util/SqlServerMigrations/SqlServerMigrations.csproj"
        );
        assert!(found.get("needs").is_none(), "{found}");
        // Without either, it is proposed with a need naming the connection string its factory reads.
        let found = propose(&[all[0], all[1], all[4], all[5]]);
        assert_eq!(
            found["definition"]["inputs"]["project"],
            "util/PostgresMigrations/PostgresMigrations.csproj"
        );
        assert_eq!(
            found["needs"],
            json!([{"kind": "configuration", "message": "util/PostgresMigrations/Factories.cs creates ShopDb with a connection string it reads from the configuration key ConnectionStrings:Postgres, which extraction doesn't set: list ConnectionStrings__Postgres in execution.environment, or add an IDesignTimeDbContextFactory<ShopDb> that uses SQLite"}])
        );
        let found = propose(&[all[0], all[1], all[2], all[3]]);
        let message = found["needs"][0]["message"].as_str().unwrap();
        assert!(message.contains("reads from settings.MySql.ConnectionString"), "{message}");
        // EF Core's in-memory provider has no relational model, so even a factory reading a connection string wins.
        let in_memory = factory(
            "InMemory",
            "        return new(new DbContextOptionsBuilder<ShopDb>().UseInMemoryDatabase(\"Shop\").Options);",
        );
        let found = propose(&[all[0], all[1], all[2], all[3], migrations("InMemory"), in_memory]);
        assert_eq!(
            found["definition"]["inputs"]["project"],
            "util/MySqlMigrations/MySqlMigrations.csproj"
        );
        let found = propose(&[all[0], all[1], migrations("InMemory"), in_memory]);
        let message = found["needs"][0]["message"].as_str().unwrap();
        assert!(message.contains("no relational model"), "{message}");
        // Among factories that need the same, the one nearest the library: one referencing it directly wins over one
        // referencing it through another project, whatever their paths.
        let indirect = (
            "a/Indirect/Indirect.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><ProjectReference Include=\"../../util/MySqlMigrations/MySqlMigrations.csproj\" /></ItemGroup></Project>",
        );
        let indirect_factory = (
            "a/Indirect/Factories.cs",
            "public class ShopDbFactory : IDesignTimeDbContextFactory<ShopDb> { public ShopDb CreateDbContext(string[] args) => new(Options()); }",
        );
        let direct = (
            "b/Direct/Direct.csproj",
            "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><ProjectReference Include=\"../../src/Data/Data.csproj\" /></ItemGroup></Project>",
        );
        let direct_factory = (
            "b/Direct/Factories.cs",
            "public class ShopDbFactory : IDesignTimeDbContextFactory<ShopDb> { public ShopDb CreateDbContext(string[] args) => new(Options()); }",
        );
        let found = propose(&[all[0], all[1], all[2], all[3], indirect, indirect_factory, direct, direct_factory]);
        assert_eq!(found["definition"]["inputs"]["project"], "b/Direct/Direct.csproj");
    }

    #[test]
    fn efcore_schema_advises_setting_a_connection_string_where_its_factory_reads_it_and_ranks_a_live_server_after() {
        let library = ("src/Data/Data.csproj", "<Project Sdk=\"Microsoft.NET.Sdk\" />");
        let context = (
            "src/Data/ShopDb.cs",
            "public class ShopDb(DbContextOptions<ShopDb> options) : DbContext(options) {}",
        );
        let reference = "<Project Sdk=\"Microsoft.NET.Sdk\"><ItemGroup><ProjectReference Include=\"../../src/Data/Data.csproj\" /></ItemGroup></Project>";
        // Settings bound from user secrets and the command line, never the environment.
        let factory = |provider: &str, options: &str| {
            format!(
                concat!(
                    "public class SettingsFactory\n",
                    "{{\n",
                    "    public ShopSettings Settings {{ get; }} = new();\n",
                    "    public SettingsFactory(string[] args)\n",
                    "    {{\n",
                    "        var config = new ConfigurationBuilder()\n",
                    "            .AddUserSecrets(\"shop-api\")\n",
                    "            .AddCommandLine(args)\n",
                    "            .Build();\n",
                    "        config.GetSection(\"Shop\").Bind(Settings);\n",
                    "    }}\n",
                    "}}\n",
                    "\n",
                    "public class ShopDbFactory : IDesignTimeDbContextFactory<ShopDb>\n",
                    "{{\n",
                    "    public ShopDb CreateDbContext(string[] args)\n",
                    "    {{\n",
                    "        var settings = new SettingsFactory(args).Settings;\n",
                    "        var connection = settings.{provider}?.ConnectionString;\n",
                    "        if (string.IsNullOrWhiteSpace(connection)) throw new Exception(\"No {provider} connection string found.\");\n",
                    "        return new(new DbContextOptionsBuilder<ShopDb>().{options}.Options);\n",
                    "    }}\n",
                    "}}\n",
                ),
                provider = provider,
                options = options
            )
        };
        let mysql = factory("MySql", "UseMySql(connection, ServerVersion.AutoDetect(connection))");
        let postgres = factory("Postgres", "UseNpgsql(connection)");
        let propose = |entries: &[(&str, &str)]| {
            let (root, files) = repository(entries);
            let contexts: Vec<_> = files
                .iter()
                .filter(|file| file.ends_with("Db.cs"))
                .map(|file| ("**/*.cs", file))
                .collect();
            let found = candidates(root.path(), &descriptor("efcore-schema"), &contexts, &files, &[]).unwrap();
            assert_eq!(found.len(), 1, "{found:?}");
            found[0].clone()
        };
        let a_mysql = [
            library,
            context,
            ("a/MySqlMigrations/MySqlMigrations.csproj", reference),
            ("a/MySqlMigrations/Factories.cs", mysql.as_str()),
        ];
        // The factory that needs only a connection string wins over the one that needs a live server, whatever their paths.
        let found = propose(&[
            a_mysql[0],
            a_mysql[1],
            a_mysql[2],
            a_mysql[3],
            ("b/PostgresMigrations/PostgresMigrations.csproj", reference),
            ("b/PostgresMigrations/Factories.cs", postgres.as_str()),
        ]);
        assert_eq!(
            found["definition"]["inputs"]["project"],
            "b/PostgresMigrations/PostgresMigrations.csproj"
        );
        assert_eq!(
            found["needs"],
            json!([{"kind": "configuration", "message": concat!(
                "b/PostgresMigrations/Factories.cs creates ShopDb with a connection string it reads from settings.Postgres?.ConnectionString, ",
                "which extraction doesn't set: ",
                "set Shop:Postgres:ConnectionString in the user secrets shop-api (dotnet user-secrets set \"Shop:Postgres:ConnectionString\" \"<connection string>\" --id shop-api) and grant HOME (APPDATA on Windows), ",
                "where they are read from, ",
                "in execution.environment, ",
                "or add an IDesignTimeDbContextFactory<ShopDb> that uses SQLite",
            )}])
        );
        // Alone, the live-server factory is proposed, saying it needs one.
        let found = propose(&a_mysql);
        assert_eq!(
            found["needs"],
            json!([{"kind": "configuration", "message": concat!(
                "a/MySqlMigrations/Factories.cs creates ShopDb with ServerVersion.AutoDetect, ",
                "which connects to a live MySQL server with the connection string it reads from settings.MySql?.ConnectionString to ask its version, ",
                "so it needs that server running, ",
                "not just a connection string: ",
                "run the server and set Shop:MySql:ConnectionString in the user secrets shop-api (dotnet user-secrets set \"Shop:MySql:ConnectionString\" \"<connection string>\" --id shop-api) and grant HOME (APPDATA on Windows), ",
                "where they are read from, ",
                "in execution.environment, ",
                "pass a fixed ServerVersion instead of AutoDetect, ",
                "or add an IDesignTimeDbContextFactory<ShopDb> that uses SQLite",
            )}])
        );
        // Read only from its command line, which extraction passes nothing: no setting to advise.
        let arguments = postgres.replace("            .AddUserSecrets(\"shop-api\")\n", "");
        let found = propose(&[
            library,
            context,
            ("b/PostgresMigrations/PostgresMigrations.csproj", reference),
            ("b/PostgresMigrations/Factories.cs", arguments.as_str()),
        ]);
        let message = found["needs"][0]["message"].as_str().unwrap();
        assert!(
            message
                .contains("only its command-line arguments set, and extraction passes it none: add an IDesignTimeDbContextFactory<ShopDb>")
                && !message.contains("execution.environment"),
            "{message}"
        );
    }
}
