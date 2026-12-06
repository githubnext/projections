//! `efcore-schema` proposals need a context: its detection patterns match every
//! C# file, so a candidate keeps only the files declaring a class that derives
//! from `DbContext` (or `IdentityDbContext<…>`, `ApiAuthorizationDbContext<…>`
//! and the like), whatever the file is named.

use std::path::Path;

const EXTRACTOR: &str = "efcore-schema";

/// The files of `matched` that declare a context class when `extractor` is
/// `efcore-schema`, else `matched` unchanged.
pub(super) fn contexts<'a>(extractor: &str, root: &Path, matched: Vec<(&'a str, &'a String)>) -> Vec<(&'a str, &'a String)> {
    if extractor != EXTRACTOR {
        return matched;
    }
    let project = crate::project::directory(root);
    let class = declaration();
    matched
        .into_iter()
        .filter(|(_, file)| super::tetragon::read(&project.join(file)).is_some_and(|text| declares_context(&class, &text)))
        .collect()
}

/// A class whose base is a context: `class AppDb : DbContext`, `partial class Store(DbContextOptions<Store> options)
/// : IdentityDbContext<User>(options)`, `class Db : Microsoft.EntityFrameworkCore.DbContext`. A generic constraint
/// (`where T : DbContext`) or `DbContextOptions` isn't one. The first group is the class's name.
fn declaration() -> regex::Regex {
    regex::Regex::new(
        r"\bclass\s+(\w+)\s*(?:<[^>{;]*>)?\s*(?:\([^){;]*\))?\s*:\s*(?:global::)?(?:\w+\.)*(?:\w*DbContext|IdentityUserContext)\b",
    )
    .expect("valid pattern")
}

fn declares_context(class: &regex::Regex, text: &str) -> bool {
    text.contains("Context") && class.is_match(&code(text))
}

/// The names of the context classes C# `text` declares.
pub(super) fn context_names(text: &str) -> Vec<String> {
    if !text.contains("Context") {
        return Vec::new();
    }
    declaration()
        .captures_iter(&code(text))
        .map(|captures| captures[1].to_owned())
        .collect()
}

/// A class implementing `IDesignTimeDbContextFactory<T>`, capturing the name of `T` without its namespace.
static FACTORY: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(
        r"\bclass\s+\w+\s*(?:<[^>{;]*>)?\s*(?:\([^){;]*\))?\s*:[^{;]*?\bIDesignTimeDbContextFactory\s*<\s*(?:global::)?(?:\w+\.)*(\w+)\s*>",
    )
    .expect("valid pattern")
});

/// The design-time factories in C# `text`: for each class that implements `IDesignTimeDbContextFactory<T>` and isn't
/// abstract, the name of `T` without its namespace, and what its class needs to create it. `dotnet ef` creates a
/// context through one before anything else, so the project holding it extracts without the application's startup. A
/// field or parameter of the interface's type isn't one.
pub(super) fn factories(text: &str) -> Vec<(String, Connection)> {
    if !text.contains("IDesignTimeDbContextFactory") {
        return Vec::new();
    }
    let source = code(text);
    FACTORY
        .captures_iter(&source)
        .filter(|captures| {
            // The declaration's modifiers: what precedes `class` since the previous statement, block or line.
            let start = captures.get(0).map_or(0, |declaration| declaration.start());
            let modifiers = source[..start].rfind(['\n', ';', '{', '}']).map_or(0, |end| end + 1);
            !source[modifiers..start].split_whitespace().any(|word| word == "abstract")
        })
        .map(|captures| {
            let declaration = captures.get(0).expect("the whole match");
            let class = declaration.start()..body_end(&source, declaration.end());
            let file = Code { text, source: &source };
            (captures[1].to_owned(), connection(file.slice(class), file))
        })
        .collect()
}

/// The index just past the class body that opens at the first `{` from `from` in `source`, where comments and
/// literals are blanked; the end of `source` when it doesn't close.
fn body_end(source: &str, from: usize) -> usize {
    let mut depth = 0usize;
    for (index, character) in source[from..].char_indices() {
        match character {
            '{' => depth += 1,
            '}' if depth == 1 => return from + index + 1,
            '}' => depth = depth.saturating_sub(1),
            _ => {}
        }
    }
    source.len()
}

/// What a design-time factory needs to create its context, in order of preference: extraction creates the context
/// through one and reads its model, but never provides it a connection string or a database server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Connection {
    /// SQLite, which needs no database server (an in-memory `Data Source=:memory:` database, or a file).
    Local,
    /// No connection string read from configuration, the environment or its arguments (one in the code, say).
    Unread,
    /// A connection string read from outside, which extraction doesn't provide.
    Read(Read),
    /// Pomelo MySQL's `ServerVersion.AutoDetect`, which connects to the server to ask its version, so it needs one
    /// running, not just a connection string: with where it reads that from, when it reads it from outside.
    Server(Option<Read>),
    /// EF Core's in-memory or Cosmos DB provider, which has no relational model to read.
    NonRelational,
}

impl Connection {
    /// Its preference: the lower the better.
    pub(super) fn rank(&self) -> u8 {
        match self {
            Self::Local => 0,
            Self::Unread => 1,
            Self::Read(_) => 2,
            Self::Server(_) => 3,
            Self::NonRelational => 4,
        }
    }
}

/// A connection string a factory reads from outside.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) struct Read {
    /// Where from, in words, when the code names it: a configuration key, an environment variable, or the member it
    /// reads (`settings.Orders.ConnectionString`).
    pub(super) from: Option<String>,
    /// What can set it.
    pub(super) source: Source,
}

/// What sets a connection string a factory reads, by the configuration sources its code adds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Source {
    /// The environment (`GetEnvironmentVariable`, `AddEnvironmentVariables` or a default host's configuration): the
    /// variable's name when the code names it or the configuration key it sets (`ConnectionStrings__Orders`).
    Environment(Option<String>),
    /// User secrets (`AddUserSecrets`) and not the environment: their id when the code names it (else its project's
    /// `UserSecretsId`), and the configuration key when the code names it.
    UserSecrets { id: Option<String>, key: Option<String> },
    /// Only its command-line arguments (`args`, `AddCommandLine`), which extraction passes none of.
    Arguments,
    /// No source its code shows.
    Unknown,
}

/// C# `text` and its `source`, with comments and literals blanked byte for byte by [`code`].
#[derive(Clone, Copy)]
struct Code<'a> {
    text: &'a str,
    source: &'a str,
}

impl<'a> Code<'a> {
    fn slice(self, range: std::ops::Range<usize>) -> Code<'a> {
        Code {
            text: &self.text[range.clone()],
            source: &self.source[range],
        }
    }

    /// The matches of `pattern` in `text` that start in code, not in a comment or a string: their literals, which
    /// `source` blanks, are what it captures.
    fn calls<'b>(self, pattern: &'b regex::Regex) -> impl Iterator<Item = regex::Captures<'a>> + 'b
    where
        'a: 'b,
    {
        pattern
            .captures_iter(self.text)
            .filter(move |captures| captures.get(0).is_some_and(|call| self.source.as_bytes()[call.start()] != b' '))
    }
}

/// What the factory `class` (in its `file`) needs: `ServerVersion.AutoDetect` needs a server; reading a connection
/// string from configuration, the environment or its arguments, without a literal to fall back to
/// (`?? "Data Source=:memory:"`), needs it set, whatever the provider; otherwise SQLite needs nothing outside the build.
fn connection(class: Code, file: Code) -> Connection {
    static LOCAL: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\bUseSqlite\s*[<(]").expect("valid pattern"));
    static NON_RELATIONAL: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\b(?:UseInMemoryDatabase|UseCosmos)\s*[<(]").expect("valid pattern"));
    static SERVER: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\bServerVersion\s*\.\s*AutoDetect\s*\(").expect("valid pattern"));
    let local = LOCAL.is_match(class.source);
    if !local && NON_RELATIONAL.is_match(class.source) {
        return Connection::NonRelational;
    }
    let read = read(class, file).filter(|_| !falls_back(class.text, class.source));
    match read {
        _ if SERVER.is_match(class.source) => Connection::Server(read),
        Some(read) => Connection::Read(read),
        None if local => Connection::Local,
        None => Connection::Unread,
    }
}

/// Whether the factory `class` (in its `file`) reads a connection string from outside, and if so where from and what
/// sets it. A constant or local named `ConnectionString` isn't read from outside, nor is a lookup in a comment or a
/// string.
fn read(class: Code, file: Code) -> Option<Read> {
    static NAMED: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r#"\b(GetConnectionString|GetEnvironmentVariable)\s*\(\s*@?"([^"]+)"\s*\)|\b\w*[Cc]onfig\w*\s*\[\s*@?"([^"]+)"\s*\]"#,
        )
        .expect("valid pattern")
    });
    static READS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r"\b(?:GetConnectionString|GetEnvironmentVariable|GetSection)\s*\(|\bGetValue\s*<|\bargs\s*\[|\b\w*[Cc]onfig\w*\s*\[|\.\s*ConnectionString\b",
        )
        .expect("valid pattern")
    });
    static MEMBER: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\b(?:\w+\??\.)+ConnectionString\b").expect("valid pattern"));
    static ARGUMENTS: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\bargs\s*\[").expect("valid pattern"));
    let (from, key) = if let Some(captures) = class.calls(&NAMED).next() {
        match (captures.get(1).map(|call| call.as_str()), captures.get(2), captures.get(3)) {
            (Some("GetEnvironmentVariable"), Some(name), _) => {
                return Some(Read {
                    from: Some(format!("the environment variable {}", name.as_str())),
                    source: Source::Environment(Some(name.as_str().to_owned())),
                });
            }
            (_, Some(name), _) => {
                let key = format!("ConnectionStrings:{}", name.as_str());
                (Some(format!("the configuration key {key}")), Some(key))
            }
            (_, _, Some(key)) => (
                Some(format!("the configuration key {}", key.as_str())),
                Some(key.as_str().to_owned()),
            ),
            _ => (None, None),
        }
    } else if READS.is_match(class.source) {
        match MEMBER.find(class.source) {
            Some(member) => {
                let member = member.as_str().replace(char::is_whitespace, "");
                let key = section(class, file).map(|section| {
                    // The members under the bound object, which the section's keys name: `settings.Orders?.ConnectionString`
                    // bound from `GetSection("App")` is `App:Orders:ConnectionString`.
                    let path = member.replace('?', "");
                    let path = path.split_once('.').map_or(path.as_str(), |(_, path)| path);
                    format!("{section}:{}", path.replace('.', ":"))
                });
                (Some(member), key)
            }
            None => (None, None),
        }
    } else {
        return None;
    };
    let arguments = ARGUMENTS.is_match(class.source);
    Some(Read {
        from,
        source: source(class, file, key, arguments),
    })
}

/// The configuration section the factory `class` (in its `file`) binds its settings from, when it binds one:
/// `GetSection("App").Bind(settings)` or `.Get<Settings>()`.
fn section(class: Code, file: Code) -> Option<String> {
    static SECTION: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"\bGetSection\s*\(\s*@?"([^"]+)"\s*\)\s*\.\s*(?:Bind|Get)\b"#).expect("valid pattern")
    });
    let sections = |code: Code| {
        let mut sections: Vec<String> = code.calls(&SECTION).map(|captures| captures[1].to_owned()).collect();
        sections.sort();
        sections.dedup();
        sections
    };
    let mut found = sections(class);
    if found.is_empty() {
        found = sections(file);
    }
    // Of several, which one holds the member isn't known.
    (found.len() == 1).then(|| found.remove(0))
}

/// What sets the connection string under configuration `key` that the factory `class` (in its `file`) reads, by the
/// configuration sources it adds, else those its file adds (a settings class beside it, say); `arguments` when it reads
/// them directly (`args[0]`). The environment wins over user secrets, and both over its arguments.
fn source(class: Code, file: Code, key: Option<String>, arguments: bool) -> Source {
    static ENVIRONMENT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r#"\bAddEnvironmentVariables\s*\(\s*(?:prefix\s*:\s*)?(?:@?"([^"]*)")?|\b(?:Host|WebHost)\s*\.\s*(?:CreateDefaultBuilder|CreateApplicationBuilder)\s*\(|\bWebApplication\s*\.\s*CreateBuilder\s*\("#,
        )
        .expect("valid pattern")
    });
    static SECRETS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"\bAddUserSecrets\s*(?:<[^>]*>)?\s*\(\s*(?:userSecretsId\s*:\s*)?(?:@?"([^"]+)")?"#).expect("valid pattern")
    });
    static COMMAND_LINE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\bAddCommandLine\s*\(").expect("valid pattern"));
    let adds = |code: Code| {
        code.calls(&ENVIRONMENT).next().is_some() || code.calls(&SECRETS).next().is_some() || code.calls(&COMMAND_LINE).next().is_some()
    };
    let scope = if adds(class) { class } else { file };
    if let Some(environment) = scope.calls(&ENVIRONMENT).next() {
        let prefix = environment.get(1).map_or("", |prefix| prefix.as_str());
        return Source::Environment(key.map(|key| format!("{prefix}{}", key.replace(':', "__"))));
    }
    if let Some(secrets) = scope.calls(&SECRETS).next() {
        return Source::UserSecrets {
            id: secrets.get(1).map(|id| id.as_str().to_owned()),
            key,
        };
    }
    if arguments || scope.calls(&COMMAND_LINE).next().is_some() {
        return Source::Arguments;
    }
    Source::Unknown
}

/// Whether the code `text` (`source` blanked) falls back to a literal (`?? "Data Source=:memory:"`) when what it reads
/// isn't set.
fn falls_back(text: &str, source: &str) -> bool {
    source.match_indices("??").any(|(at, _)| {
        let after = text[at + 2..].trim_start();
        ["\"", "@\"", "$\""].iter().any(|quote| after.starts_with(quote))
    })
}

/// C# `text` with its comments and string and character literals (regular, verbatim, interpolated and raw) blanked,
/// so only declarations are left to match. Each blanked character becomes as many spaces as its bytes, and lines are
/// kept, so an index into it is the same index into `text`.
fn code(text: &str) -> String {
    let chars: Vec<char> = text.chars().collect();
    let at = |index: usize| chars.get(index).copied();
    let mut code = String::with_capacity(text.len());
    let mut index = 0;
    while let Some(character) = at(index) {
        // The index just past a comment or literal starting here.
        let skipped = match (character, at(index + 1)) {
            ('/', Some('/')) => Some((index..chars.len()).find(|&end| chars[end] == '\n').unwrap_or(chars.len())),
            ('/', Some('*')) => Some(
                (index + 3..chars.len())
                    .find(|&end| chars[end - 1] == '*' && chars[end] == '/')
                    .map_or(chars.len(), |end| end + 1),
            ),
            ('"', _) => Some(string(
                &chars,
                index,
                chars[..index].iter().rev().take(2).any(|&before| before == '@'),
            )),
            ('\'', _) => {
                // The quote, an escape's backslash, the character, then on to the closing quote (`'\u0041'`).
                let mut end = index + 2 + usize::from(at(index + 1) == Some('\\'));
                while at(end).is_some_and(|next| next != '\'' && next != '\n') {
                    end += 1;
                }
                Some(end + 1)
            }
            _ => None,
        };
        match skipped {
            Some(end) => {
                // Blanked byte for byte, keeping its lines, so positions in it are positions in `text`.
                for &blanked in &chars[index..end.min(chars.len())] {
                    if blanked == '\n' {
                        code.push('\n');
                    } else {
                        code.extend(std::iter::repeat_n(' ', blanked.len_utf8()));
                    }
                }
                index = end;
            }
            None => {
                code.push(character);
                index += 1;
            }
        }
    }
    code
}

/// The index just past the string literal whose first quote is at `start`.
fn string(chars: &[char], start: usize, verbatim: bool) -> usize {
    let quotes = chars[start..].iter().take_while(|&&quote| quote == '"').count();
    // `""` is an empty string; three or more quotes open a raw string, closed by as many.
    if quotes == 2 {
        return start + 2;
    }
    if quotes >= 3 {
        let mut index = start + quotes;
        while index < chars.len() {
            let run = chars[index..].iter().take_while(|&&quote| quote == '"').count();
            if run >= quotes {
                return index + run;
            }
            index += run.max(1);
        }
        return chars.len();
    }
    let mut index = start + 1;
    while index < chars.len() {
        match chars[index] {
            '\\' if !verbatim => index += 2,
            '"' if verbatim && chars.get(index + 1) == Some(&'"') => index += 2,
            '"' => return index + 1,
            _ => index += 1,
        }
    }
    chars.len()
}

#[cfg(test)]
mod tests {
    use super::{Connection, Read, Source, context_names, contexts, declaration, declares_context, factories};
    use std::fs;

    #[test]
    fn contexts_are_found_by_their_base_class_not_their_file_name() {
        let class = declaration();
        for text in [
            "public class DatabaseContext : DbContext\n{\n}",
            "public sealed partial class Store(DbContextOptions<Store> options)\n    : IdentityDbContext<AppUser, IdentityRole, string>(options) { }",
            "class Db : Microsoft.EntityFrameworkCore.DbContext, IDisposable {}",
            "internal class Tenants<TKey> : global::Microsoft.EntityFrameworkCore.DbContext {}",
            "public class Users : IdentityDbContext {}",
            "/* a context */ public class Db /* ours */ : DbContext { string s = \"}\"; char c = '\\''; }",
        ] {
            assert!(declares_context(&class, text), "{text}");
        }
        for text in [
            "public class Repository<T> where T : DbContext {}",
            "public class Options : DbContextOptionsBuilder {}",
            "services.AddDbContext<DatabaseContext>();",
            "public class AppDbContextFactory : IDesignTimeDbContextFactory<AppDbContext> {}",
            "public partial class Initial : Migration {}",
            "// class DatabaseContext : DbContext {}\npublic class Users {}",
            "/* public class DatabaseContext : DbContext {} */",
            "const string Example = \"class DatabaseContext : DbContext {}\";",
            "var example = @\"class \"\"A\"\" : DbContext\" + $\"\"\"\n  class B : DbContext\n  \"\"\";",
        ] {
            assert!(!declares_context(&class, text), "{text}");
        }

        let root = tempfile::tempdir().unwrap();
        fs::create_dir_all(root.path().join("src/Data")).unwrap();
        fs::write(
            root.path().join("src/Data/DatabaseContext.cs"),
            "namespace App.Data;\npublic class DatabaseContext(DbContextOptions<DatabaseContext> options) : DbContext(options) {}\n",
        )
        .unwrap();
        fs::write(
            root.path().join("src/Program.cs"),
            "builder.Services.AddDbContext<DatabaseContext>();\n",
        )
        .unwrap();
        let files = ["src/Data/DatabaseContext.cs".to_owned(), "src/Program.cs".to_owned()];
        let matched = files.iter().map(|file| ("**/*.cs", file)).collect::<Vec<_>>();
        assert_eq!(
            contexts("efcore-schema", root.path(), matched.clone()),
            vec![("**/*.cs", &files[0])]
        );
        assert_eq!(contexts("dotnet-di", root.path(), matched.clone()), matched);
    }

    #[test]
    fn context_names_and_the_contexts_design_time_factories_create_are_read_from_code() {
        assert_eq!(
            context_names(
                "public class ShopDb : DbContext {}\n// class Old : DbContext {}\ninternal class Audit : IdentityDbContext<User> {}"
            ),
            ["ShopDb", "Audit"]
        );
        assert!(context_names("public class Users {}").is_empty());
        assert_eq!(
            factory_contexts(
                "public class ShopFactory : IDesignTimeDbContextFactory<App.Data.ShopDb>\n{\n    public ShopDb CreateDbContext(string[] args) => new();\n}\n// IDesignTimeDbContextFactory<Commented>"
            ),
            ["ShopDb"]
        );
        assert!(factory_contexts("services.AddDbContext<ShopDb>();").is_empty());
        // Only a class that implements the interface and can be created is a factory.
        assert!(factory_contexts("private readonly IDesignTimeDbContextFactory<ShopDb> factory;").is_empty());
        assert!(factory_contexts("public abstract class Base : IDesignTimeDbContextFactory<ShopDb> {}").is_empty());
        assert_eq!(
            factory_contexts("internal sealed class F : Base,\n    IDesignTimeDbContextFactory<global::A.ShopDb> {}"),
            ["ShopDb"]
        );
    }

    /// The contexts the design-time factories in C# `text` create.
    fn factory_contexts(text: &str) -> Vec<String> {
        factories(text).into_iter().map(|(name, _)| name).collect()
    }

    #[test]
    fn a_factory_is_classified_by_the_connection_string_it_needs() {
        let classify = |body: &str| {
            let found = factories(&format!(
                "class F : IDesignTimeDbContextFactory<ShopDb>\n{{\n    public ShopDb CreateDbContext(string[] args)\n    {{\n        {body}\n    }}\n}}\n"
            ));
            assert_eq!(found.len(), 1, "{found:?}");
            found[0].1.clone()
        };
        let environment = |variable: &str| {
            Connection::Read(Read {
                from: Some(format!("the environment variable {variable}")),
                source: Source::Environment(Some(variable.to_owned())),
            })
        };
        let read = |from: &str| {
            Connection::Read(Read {
                from: Some(from.to_owned()),
                source: Source::Unknown,
            })
        };
        assert_eq!(
            classify("o.UseNpgsql(Environment.GetEnvironmentVariable(\"ORDERS_DB\") ?? throw new Exception());"),
            environment("ORDERS_DB")
        );
        assert_eq!(
            classify("o.UseSqlServer(configuration[\"ConnectionStrings:Orders\"]);"),
            read("the configuration key ConnectionStrings:Orders")
        );
        assert_eq!(
            classify("var c = settings.MySql?.ConnectionString; if (c is null) throw new Exception(); o.UseMySql(c);"),
            read("settings.MySql?.ConnectionString")
        );
        assert_eq!(
            classify("o.UseNpgsql(args[0]);"),
            Connection::Read(Read {
                from: None,
                source: Source::Arguments
            })
        );
        // A lookup in a comment or a string isn't one it makes.
        assert_eq!(
            classify(
                "// o.UseNpgsql(Environment.GetEnvironmentVariable(\"OLD_DB\"));\n o.UseNpgsql(Environment.GetEnvironmentVariable(\"ORDERS_DB\"));"
            ),
            environment("ORDERS_DB")
        );
        assert_eq!(
            classify(
                "// Was Environment.GetEnvironmentVariable(\"OLD_DB\").\n o.UseNpgsql(\"\"\"Host=h;Note=GetEnvironmentVariable(\"X\")\"\"\");"
            ),
            Connection::Unread
        );
        // A constant named ConnectionString is in the code, not read from outside; reading the model never connects.
        assert_eq!(
            classify("const string ConnectionString = \"Host=localhost;Database=shop\"; o.UseNpgsql(ConnectionString);"),
            Connection::Unread
        );
        // SQLite needs nothing outside the build when what it reads falls back to a literal, and something when not.
        assert_eq!(
            classify("o.UseSqlite(settings.Sqlite?.ConnectionString ?? \"Data Source=:memory:\");"),
            Connection::Local
        );
        assert_eq!(
            classify("var c = Environment.GetEnvironmentVariable(\"SHOP_DB\") ?? throw new Exception(); o.UseSqlite(c);"),
            environment("SHOP_DB")
        );
        // EF Core's in-memory provider has no relational model to read.
        assert_eq!(classify("o.UseInMemoryDatabase(\"Orders\");"), Connection::NonRelational);
        // Each factory in a file by its own class.
        let file = "class ShopFactory : IDesignTimeDbContextFactory<ShopDb>\n{\n    public ShopDb CreateDbContext(string[] args) => new(o.UseNpgsql(Environment.GetEnvironmentVariable(\"SHOP_DB\")));\n}\n\nclass AuditFactory : IDesignTimeDbContextFactory<AuditDb>\n{\n    public AuditDb CreateDbContext(string[] args) => new(o.UseSqlite(\"Data Source=:memory:\"));\n}\n";
        assert_eq!(
            factories(file),
            [
                ("ShopDb".to_owned(), environment("SHOP_DB")),
                ("AuditDb".to_owned(), Connection::Local)
            ]
        );
    }

    #[test]
    fn a_connection_string_is_set_by_the_configuration_sources_its_factory_adds() {
        // A settings class beside the factory builds the configuration and binds a section of it.
        let settings = |sources: &str| {
            format!(
                "public class SettingsFactory\n{{\n    public ShopSettings Settings {{ get; }} = new();\n    public SettingsFactory(string[] args)\n    {{\n        var config = new ConfigurationBuilder(){sources}.Build();\n        config.GetSection(\"Shop\").Bind(Settings);\n    }}\n}}\n\npublic class ShopDbFactory : IDesignTimeDbContextFactory<ShopDb>\n{{\n    public ShopDb CreateDbContext(string[] args)\n    {{\n        var settings = new SettingsFactory(args).Settings;\n        var connection = settings.Postgres?.ConnectionString;\n        if (string.IsNullOrWhiteSpace(connection)) throw new Exception(\"No connection string.\");\n        return new(new DbContextOptionsBuilder<ShopDb>().UseNpgsql(connection).Options);\n    }}\n}}\n"
            )
        };
        let source = |sources: &str| match &factories(&settings(sources))[..] {
            [(_, Connection::Read(Read { from, source }))] => {
                assert_eq!(from.as_deref(), Some("settings.Postgres?.ConnectionString"));
                source.clone()
            }
            found => panic!("{found:?}"),
        };
        let key = Some("Shop:Postgres:ConnectionString".to_owned());
        // User secrets and its arguments, not the environment: the secrets' id and key, never an environment variable.
        assert_eq!(
            source(".AddUserSecrets(\"shop-api\").AddCommandLine(args)"),
            Source::UserSecrets {
                id: Some("shop-api".to_owned()),
                key: key.clone()
            }
        );
        assert_eq!(
            source(".AddUserSecrets<SettingsFactory>()"),
            Source::UserSecrets {
                id: None,
                key: key.clone()
            }
        );
        assert_eq!(source(".AddCommandLine(args)"), Source::Arguments);
        // The environment, with its prefix, wins: the variable that sets the key.
        assert_eq!(
            source(".AddUserSecrets(\"shop-api\").AddEnvironmentVariables(\"SHOP_\")"),
            Source::Environment(Some("SHOP_Shop__Postgres__ConnectionString".to_owned()))
        );
        assert_eq!(source(".AddJsonFile(\"appsettings.json\")"), Source::Unknown);
        // A source named only in a comment isn't added.
        assert_eq!(source("/* .AddEnvironmentVariables() */.AddCommandLine(args)"), Source::Arguments);
        // A factory that builds its own configuration, from a default host's (which reads the environment).
        assert_eq!(
            factories(
                "class F : IDesignTimeDbContextFactory<ShopDb>\n{\n    public ShopDb CreateDbContext(string[] args)\n    {\n        var builder = WebApplication.CreateBuilder(args);\n        return new(o.UseNpgsql(builder.Configuration.GetConnectionString(\"Shop\")));\n    }\n}\n"
            )[0]
                .1,
            Connection::Read(Read {
                from: Some("the configuration key ConnectionStrings:Shop".to_owned()),
                source: Source::Environment(Some("ConnectionStrings__Shop".to_owned())),
            })
        );
    }

    #[test]
    fn a_factory_that_auto_detects_its_mysql_server_needs_one_running() {
        let classify = |body: &str| {
            factories(&format!(
                "class F : IDesignTimeDbContextFactory<ShopDb>\n{{\n    public ShopDb CreateDbContext(string[] args)\n    {{\n        {body}\n    }}\n}}\n"
            ))[0]
                .1
                .clone()
        };
        assert_eq!(
            classify("var c = Environment.GetEnvironmentVariable(\"SHOP_DB\"); o.UseMySql(c, ServerVersion.AutoDetect(c));"),
            Connection::Server(Some(Read {
                from: Some("the environment variable SHOP_DB".to_owned()),
                source: Source::Environment(Some("SHOP_DB".to_owned())),
            }))
        );
        // A connection string in the code still has to reach a server.
        assert_eq!(
            classify("const string C = \"Server=localhost\"; o.UseMySql(C, ServerVersion.AutoDetect(C));"),
            Connection::Server(None)
        );
        // A fixed server version doesn't connect.
        assert_eq!(
            classify("o.UseMySql(\"Server=localhost\", new MySqlServerVersion(new Version(8, 0))); // not ServerVersion.AutoDetect(c)"),
            Connection::Unread
        );
        assert!(
            Connection::Server(None).rank()
                > Connection::Read(Read {
                    from: None,
                    source: Source::Unknown
                })
                .rank()
        );
        assert!(Connection::Server(None).rank() < Connection::NonRelational.rank());
    }
}
