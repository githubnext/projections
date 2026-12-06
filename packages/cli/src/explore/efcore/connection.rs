//! What a design-time factory needs to create its context: whether it reads a connection string from outside, from
//! where, and what sets it.

/// What a design-time factory needs to create its context, in order of preference: extraction creates the context
/// through one and reads its model, but never provides it a connection string or a database server.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::explore) enum Connection {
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
    pub(in crate::explore) fn rank(&self) -> u8 {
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
pub(in crate::explore) struct Read {
    /// Where from, in words, when the code names it: a configuration key, an environment variable, or the member it
    /// reads (`settings.Orders.ConnectionString`).
    pub(in crate::explore) from: Option<String>,
    /// What can set it.
    pub(in crate::explore) source: Source,
}

/// What sets a connection string a factory reads, by the configuration sources its code adds.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::explore) enum Source {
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

/// C# `text` and its `source`, with comments and literals blanked byte for byte by [`super::code`].
#[derive(Clone, Copy)]
pub(super) struct Code<'a> {
    pub(super) text: &'a str,
    pub(super) source: &'a str,
}

impl<'a> Code<'a> {
    pub(super) fn slice(self, range: std::ops::Range<usize>) -> Code<'a> {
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
pub(super) fn connection(class: Code, file: Code) -> Connection {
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

#[cfg(test)]
mod tests {
    use super::{Connection, Read, Source};
    use crate::explore::efcore::factories;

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
                concat!(
                    "public class SettingsFactory\n",
                    "{{\n",
                    "    public ShopSettings Settings {{ get; }} = new();\n",
                    "    public SettingsFactory(string[] args)\n",
                    "    {{\n",
                    "        var config = new ConfigurationBuilder(){sources}.Build();\n",
                    "        config.GetSection(\"Shop\").Bind(Settings);\n",
                    "    }}\n",
                    "}}\n",
                    "\n",
                    "public class ShopDbFactory : IDesignTimeDbContextFactory<ShopDb>\n",
                    "{{\n",
                    "    public ShopDb CreateDbContext(string[] args)\n",
                    "    {{\n",
                    "        var settings = new SettingsFactory(args).Settings;\n",
                    "        var connection = settings.Postgres?.ConnectionString;\n",
                    "        if (string.IsNullOrWhiteSpace(connection)) throw new Exception(\"No connection string.\");\n",
                    "        return new(new DbContextOptionsBuilder<ShopDb>().UseNpgsql(connection).Options);\n",
                    "    }}\n",
                    "}}\n",
                ),
                sources = sources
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
