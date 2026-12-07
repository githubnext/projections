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
mod tests;
