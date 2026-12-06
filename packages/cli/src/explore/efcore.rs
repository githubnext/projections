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
            (captures[1].to_owned(), connection(&text[class.clone()], &source[class]))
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
/// through one and reads its model, but never provides it a connection string.
#[derive(Clone, Debug, PartialEq, Eq)]
pub(super) enum Connection {
    /// SQLite, which needs no database server (an in-memory `Data Source=:memory:` database, or a file).
    Local,
    /// No connection string read from configuration, the environment or its arguments (one in the code, say).
    Unread,
    /// A connection string read from outside, which extraction doesn't provide: where from, when the code names it.
    Read(Option<String>),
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
            Self::NonRelational => 3,
        }
    }
}

/// What the factory class `text` (`source` with its comments and literals blanked) needs: reading a connection string
/// from configuration, the environment or its arguments, without a literal to fall back to (`?? "Data Source=:memory:"`),
/// needs it set, whatever the provider; otherwise SQLite needs nothing outside the build.
fn connection(text: &str, source: &str) -> Connection {
    static LOCAL: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\bUseSqlite\s*[<(]").expect("valid pattern"));
    static NON_RELATIONAL: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\b(?:UseInMemoryDatabase|UseCosmos)\s*[<(]").expect("valid pattern"));
    let local = LOCAL.is_match(source);
    if !local && NON_RELATIONAL.is_match(source) {
        return Connection::NonRelational;
    }
    match read(text, source) {
        Some(from) if !falls_back(text, source) => Connection::Read(from),
        _ if local => Connection::Local,
        _ => Connection::Unread,
    }
}

/// Whether the code `text` (`source` blanked) reads a connection string from outside, and if so where from, in words
/// when it names it: a configuration key (`ConnectionStrings:Orders`, which `ConnectionStrings__Orders` sets from the
/// environment), an environment variable, or the member it reads (`settings.Orders.ConnectionString`). A constant or
/// local named `ConnectionString` isn't read from outside, nor is a lookup in a comment or a string.
fn read(text: &str, source: &str) -> Option<Option<String>> {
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
    // A match in code, not in a comment or a string: `source` blanks those, keeping every byte where it was.
    let named = NAMED
        .captures_iter(text)
        .find(|captures| captures.get(0).is_some_and(|call| source.as_bytes()[call.start()] != b' '));
    if let Some(captures) = named {
        return Some(Some(
            match (captures.get(1).map(|call| call.as_str()), captures.get(2), captures.get(3)) {
                (Some("GetEnvironmentVariable"), Some(name), _) => format!("the environment variable {}", name.as_str()),
                (_, Some(name), _) => {
                    let key = format!("ConnectionStrings:{}", name.as_str());
                    format!("the configuration key {key} ({})", key.replace(':', "__"))
                }
                (_, _, Some(key)) => format!("the configuration key {} ({})", key.as_str(), key.as_str().replace(':', "__")),
                _ => return Some(None),
            },
        ));
    }
    READS
        .is_match(source)
        .then(|| MEMBER.find(source).map(|member| member.as_str().replace(char::is_whitespace, "")))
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
    use super::{Connection, context_names, contexts, declaration, declares_context, factories};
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
        let read = |from: &str| Connection::Read(Some(from.to_owned()));
        assert_eq!(
            classify("o.UseNpgsql(Environment.GetEnvironmentVariable(\"ORDERS_DB\") ?? throw new Exception());"),
            read("the environment variable ORDERS_DB")
        );
        assert_eq!(
            classify("o.UseSqlServer(configuration[\"ConnectionStrings:Orders\"]);"),
            read("the configuration key ConnectionStrings:Orders (ConnectionStrings__Orders)")
        );
        assert_eq!(
            classify("var c = settings.MySql?.ConnectionString; if (c is null) throw new Exception(); o.UseMySql(c);"),
            read("settings.MySql?.ConnectionString")
        );
        assert_eq!(classify("o.UseNpgsql(args[0]);"), Connection::Read(None));
        // A lookup in a comment or a string isn't one it makes.
        assert_eq!(
            classify(
                "// o.UseNpgsql(Environment.GetEnvironmentVariable(\"OLD_DB\"));\n o.UseNpgsql(Environment.GetEnvironmentVariable(\"ORDERS_DB\"));"
            ),
            read("the environment variable ORDERS_DB")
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
            read("the environment variable SHOP_DB")
        );
        // EF Core's in-memory provider has no relational model to read.
        assert_eq!(classify("o.UseInMemoryDatabase(\"Orders\");"), Connection::NonRelational);
        // Each factory in a file by its own class.
        let file = "class ShopFactory : IDesignTimeDbContextFactory<ShopDb>\n{\n    public ShopDb CreateDbContext(string[] args) => new(o.UseNpgsql(Environment.GetEnvironmentVariable(\"SHOP_DB\")));\n}\n\nclass AuditFactory : IDesignTimeDbContextFactory<AuditDb>\n{\n    public AuditDb CreateDbContext(string[] args) => new(o.UseSqlite(\"Data Source=:memory:\"));\n}\n";
        assert_eq!(
            factories(file),
            [
                ("ShopDb".to_owned(), read("the environment variable SHOP_DB")),
                ("AuditDb".to_owned(), Connection::Local)
            ]
        );
    }
}
