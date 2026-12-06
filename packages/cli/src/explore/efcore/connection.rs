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
    /// User secrets (`AddUserSecrets`) and not the environment: which, and the configuration key when the code names it.
    UserSecrets { id: SecretsId, key: Option<String> },
    /// Only its command-line arguments (`args`, `AddCommandLine`), which extraction passes none of.
    Arguments,
    /// No source its code shows.
    Unknown,
}

/// The user secrets a factory reads.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(in crate::explore) enum SecretsId {
    /// Named in the code (`AddUserSecrets("shop-api")`).
    Named(String),
    /// The factory's project's `UserSecretsId`: an assembly's (`AddUserSecrets<Program>()`) whose type its file declares.
    Assembly,
    /// The `UserSecretsId` of the assembly of a type the factory's file doesn't declare, which another project may.
    OfType(String),
    /// An id the code computes (`AddUserSecrets(SecretsId)`).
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
    static ENVIRONMENT: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\bGetEnvironmentVariable\s*\(").expect("valid pattern"));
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
    } else if ARGUMENTS.is_match(class.source) {
        // Its arguments directly (`args[0]`), whatever configuration it also builds.
        return Some(Read {
            from: None,
            source: Source::Arguments,
        });
    } else if ENVIRONMENT.is_match(class.source) {
        // An environment variable the code doesn't name with a literal (`GetEnvironmentVariable(Variable)`).
        return Some(Read {
            from: None,
            source: Source::Environment(None),
        });
    } else if READS.is_match(class.source) {
        match MEMBER.find(class.source) {
            Some(member) => {
                let member = member.as_str().replace(char::is_whitespace, "");
                let key =
                    section(class, &helpers(class, file)).and_then(|(section, target)| bound_key(&section, target.as_deref(), &member));
                (Some(member), key)
            }
            None => (None, None),
        }
    } else {
        return None;
    };
    Some(Read {
        from,
        source: source(class, file, &helpers(class, file), key),
    })
}

/// The other classes in `file` that the factory `class` names (a settings class beside it that builds its
/// configuration, say), whose configuration sources are the factory's when it adds none of its own.
fn helpers<'a>(class: Code<'a>, file: Code<'a>) -> Vec<Code<'a>> {
    static CLASS: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\bclass\s+(\w+)").expect("valid pattern"));
    CLASS
        .captures_iter(file.source)
        .filter_map(|captures| {
            let declaration = captures.get(0)?;
            let body = declaration.start()..super::body_end(file.source, declaration.end());
            let name = regex::Regex::new(&format!(r"\b{}\b", &captures[1])).ok()?;
            (file.slice(body.clone()).source != class.source && name.is_match(class.source)).then(|| file.slice(body))
        })
        .collect()
}

/// The configuration section the factory `class` (else the `helpers` it names) binds its settings from, when it binds
/// one, and the object it binds it to, if it names one: `GetSection("App").GetSection("Db").Bind(settings.Db)` is
/// `App:Db` bound to `settings.Db`, `GetSection("App").Get<Settings>()` is `App`.
fn section(class: Code, helpers: &[Code]) -> Option<(String, Option<String>)> {
    static SECTION: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r#"\bGetSection\s*\(\s*@?"[^"]+"\s*\)\s*\.\s*(?:GetSection\s*\(\s*@?"[^"]+"\s*\)\s*\.\s*)*(?:Bind\s*\(\s*(?:instance\s*:\s*)?([\w.]+)|Get\b)"#,
        )
        .expect("valid pattern")
    });
    static NAME: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| regex::Regex::new(r#""([^"]+)""#).expect("valid pattern"));
    let bound = |captures: regex::Captures| {
        let names: Vec<&str> = NAME
            .captures_iter(&captures[0])
            .map(|name| name.get(1).map_or("", |n| n.as_str()))
            .collect();
        (names.join(":"), captures.get(1).map(|target| target.as_str().to_owned()))
    };
    let sections = |codes: &[Code]| {
        let mut sections: Vec<(String, Option<String>)> = codes.iter().flat_map(|code| code.calls(&SECTION).map(bound)).collect();
        sections.sort();
        sections.dedup();
        sections
    };
    let mut found = sections(&[class]);
    if found.is_empty() {
        found = sections(helpers);
    }
    // Of several, which one holds the member isn't known.
    (found.len() == 1).then(|| found.remove(0))
}

/// The configuration key under `section` that a read of `member` names, when `section` is bound to `target` (else to
/// the object a `Get<T>()` returns): the member's path below the bound object, `settings.Orders?.ConnectionString`
/// (or `this.settings…`) bound from `App` is `App:Orders:ConnectionString`. The member's first name may be another
/// name for the bound object's (`settings` for a helper's `Settings`), but the rest of the bound path must be the
/// member's; otherwise which key it reads isn't known.
fn bound_key(section: &str, target: Option<&str>, member: &str) -> Option<String> {
    let names = |path: &str| -> Vec<String> {
        let path = path.replace('?', "");
        let path = path.strip_prefix("this.").or_else(|| path.strip_prefix("base.")).unwrap_or(&path);
        path.split('.').map(str::to_owned).collect()
    };
    let member = names(member);
    let target = target.map_or_else(|| vec![String::new()], names);
    let below = member.get(target.len()..).filter(|below| !below.is_empty())?;
    (member[1..target.len()] == target[1..]).then(|| format!("{section}:{}", below.join(":")))
}

/// What sets the connection string under configuration `key` that the factory `class` reads, by the configuration
/// sources it adds, else those the `helpers` it names add. The environment wins over user secrets, and both over its
/// command line.
fn source(class: Code, file: Code, helpers: &[Code], key: Option<String>) -> Source {
    static ENVIRONMENT: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r#"\bAddEnvironmentVariables\s*\(\s*(?:prefix\s*:\s*)?(?:@?"([^"]*)"\s*)?(\))?|\b(?:Host|WebHost)\s*\.\s*(?:CreateDefaultBuilder|CreateApplicationBuilder)\s*\(|\bWebApplication\s*\.\s*CreateBuilder\s*\("#,
        )
        .expect("valid pattern")
    });
    static SECRETS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r#"\bAddUserSecrets\s*(<[^>]*>)?\s*\(\s*(?:userSecretsId\s*:\s*)?(?:@?"([^"]+)"\s*[,)])?"#)
            .expect("valid pattern")
    });
    static COMMAND_LINE: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\bAddCommandLine\s*\(").expect("valid pattern"));
    /// The first call `pattern` matches in `codes`, and the code it is in.
    fn first<'a>(codes: &[Code<'a>], pattern: &regex::Regex) -> Option<(Code<'a>, regex::Captures<'a>)> {
        codes
            .iter()
            .find_map(|code| code.calls(pattern).next().map(|captures| (*code, captures)))
    }
    let adds = |codes: &[Code]| {
        [&*ENVIRONMENT, &*SECRETS, &*COMMAND_LINE]
            .iter()
            .any(|pattern| first(codes, pattern).is_some())
    };
    let scopes: &[Code] = if adds(&[class]) { &[class] } else { helpers };
    if let Some((_, environment)) = first(scopes, &ENVIRONMENT) {
        // A host's configuration, or `AddEnvironmentVariables()` with a literal prefix or none: a prefix the code
        // computes leaves the variable unknown.
        let prefix = match (environment.get(0).map(|call| call.as_str()), environment.get(2)) {
            (Some(call), None) if call.starts_with("AddEnvironmentVariables") => None,
            _ => Some(environment.get(1).map_or("", |prefix| prefix.as_str())),
        };
        return Source::Environment(prefix.and_then(|prefix| key.map(|key| format!("{prefix}{}", key.replace(':', "__")))));
    }
    if let Some((code, secrets)) = first(scopes, &SECRETS) {
        static TYPE_OF: std::sync::LazyLock<regex::Regex> =
            std::sync::LazyLock::new(|| regex::Regex::new(r"\btypeof\s*\(\s*([\w.]+)").expect("valid pattern"));
        // An assembly's id is the factory's project's when the factory's file declares the type it is taken from.
        let assembly = |name: &str| {
            let name = name.rsplit('.').next().unwrap_or(name);
            let declared = regex::Regex::new(&format!(r"\b(?:class|record|struct)\s+{}\b", regex::escape(name)));
            if declared.is_ok_and(|declared| declared.is_match(file.source)) {
                SecretsId::Assembly
            } else {
                SecretsId::OfType(name.to_owned())
            }
        };
        let id = match (secrets.get(2), secrets.get(1)) {
            (Some(id), _) => SecretsId::Named(id.as_str().to_owned()),
            (None, Some(generic)) => assembly(generic.as_str().trim_matches(['<', '>', ' '])),
            (None, None) => {
                // `AddUserSecrets(typeof(Program).Assembly)` names a type's assembly, `GetExecutingAssembly()` the
                // factory's own; `AddUserSecrets(SecretsId)` an id the code computes.
                let end = secrets.get(0).map_or(0, |call| call.end());
                let argument = code.source[end..].split([';', '\n']).next().unwrap_or_default();
                match TYPE_OF.captures(argument) {
                    Some(type_of) => assembly(&type_of[1]),
                    None if argument.contains("Assembly") => SecretsId::Assembly,
                    None => SecretsId::Unknown,
                }
            }
        };
        return Source::UserSecrets { id, key };
    }
    if first(scopes, &COMMAND_LINE).is_some() {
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
    use super::{Connection, Read, SecretsId, Source};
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
        // Its arguments directly, though it builds configuration from the environment too.
        assert_eq!(
            classify("var c = new ConfigurationBuilder().AddEnvironmentVariables().Build(); o.UseNpgsql(args[0]);"),
            Connection::Read(Read {
                from: None,
                source: Source::Arguments
            })
        );
        // An environment variable it doesn't name with a literal.
        assert_eq!(
            classify("o.UseNpgsql(Environment.GetEnvironmentVariable(Variable));"),
            Connection::Read(Read {
                from: None,
                source: Source::Environment(None)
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
                id: SecretsId::Named("shop-api".to_owned()),
                key: key.clone()
            }
        );
        assert_eq!(
            source(".AddUserSecrets<SettingsFactory>()"),
            Source::UserSecrets {
                id: SecretsId::Assembly,
                key: key.clone()
            }
        );
        assert_eq!(source(".AddCommandLine(args)"), Source::Arguments);
        // The environment, with its prefix, wins: the variable that sets the key.
        assert_eq!(
            source(".AddUserSecrets(\"shop-api\").AddEnvironmentVariables(\"SHOP_\")"),
            Source::Environment(Some("SHOP_Shop__Postgres__ConnectionString".to_owned()))
        );
        // An id or prefix the code computes isn't known; an assembly's id is its project's.
        assert_eq!(
            source(".AddUserSecrets(SecretsId)"),
            Source::UserSecrets {
                id: SecretsId::Unknown,
                key: key.clone()
            }
        );
        assert_eq!(
            source(".AddUserSecrets(typeof(SettingsFactory).Assembly)"),
            Source::UserSecrets {
                id: SecretsId::Assembly,
                key: key.clone()
            }
        );
        assert_eq!(source(".AddEnvironmentVariables(Prefix)"), Source::Environment(None));
        assert_eq!(source(".AddEnvironmentVariables(\"SHOP_\" + Suffix)"), Source::Environment(None));
        // A class the factory doesn't name adds nothing to its configuration.
        let unrelated = format!(
            "{}\nclass Audit {{ IConfiguration Build() => new ConfigurationBuilder().AddEnvironmentVariables().Build(); }}\n",
            settings(".AddUserSecrets(\"shop-api\")")
        );
        assert!(matches!(
            &factories(&unrelated)[0].1,
            Connection::Read(Read {
                source: Source::UserSecrets { .. },
                ..
            })
        ));
        // A member read through `this` is under the bound section all the same.
        let qualified = settings(".AddEnvironmentVariables()").replace("settings.Postgres", "this.settings.Postgres");
        assert_eq!(
            factories(&qualified)[0].1,
            Connection::Read(Read {
                from: Some("this.settings.Postgres?.ConnectionString".to_owned()),
                source: Source::Environment(Some("Shop__Postgres__ConnectionString".to_owned())),
            })
        );
        // A type's assembly that the factory's file doesn't declare may be another project's.
        assert_eq!(
            source(".AddUserSecrets<Program>()"),
            Source::UserSecrets {
                id: SecretsId::OfType("Program".to_owned()),
                key: key.clone()
            }
        );
        assert_eq!(
            source(".AddUserSecrets(typeof(Shop.Api.Program).Assembly)"),
            Source::UserSecrets {
                id: SecretsId::OfType("Program".to_owned()),
                key: key.clone()
            }
        );
        // The key is the member's path below the bound object, under the whole chain of sections; a member that isn't
        // below it reads a key that isn't known.
        let bound = |binding: &str| {
            let code = settings(".AddEnvironmentVariables()").replace("config.GetSection(\"Shop\").Bind(Settings)", binding);
            match &factories(&code)[..] {
                [(_, Connection::Read(Read { source, .. }))] => source.clone(),
                found => panic!("{found:?}"),
            }
        };
        assert_eq!(
            bound("config.GetSection(\"Shop\").GetSection(\"Inner\").Bind(Settings)"),
            Source::Environment(Some("Shop__Inner__Postgres__ConnectionString".to_owned()))
        );
        assert_eq!(
            bound("config.GetSection(\"Shop\").Bind(Settings.Postgres)"),
            Source::Environment(Some("Shop__ConnectionString".to_owned()))
        );
        assert_eq!(bound("config.GetSection(\"Shop\").Bind(Settings.Audit)"), Source::Environment(None));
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
