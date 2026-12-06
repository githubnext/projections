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

/// The contexts the design-time factories in C# `text` create: for each class that implements
/// `IDesignTimeDbContextFactory<T>` and isn't abstract, the name of `T` without its namespace. `dotnet ef` creates a
/// context through one before anything else, so the project holding it extracts without the application's startup. A
/// field or parameter of the interface's type isn't one.
pub(super) fn factory_contexts(text: &str) -> Vec<String> {
    static FACTORY: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(
            r"\bclass\s+\w+\s*(?:<[^>{;]*>)?\s*(?:\([^){;]*\))?\s*:[^{;]*?\bIDesignTimeDbContextFactory\s*<\s*(?:global::)?(?:\w+\.)*(\w+)\s*>",
        )
        .expect("valid pattern")
    });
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
        .map(|captures| captures[1].to_owned())
        .collect()
}

/// What the design-time factories in a C# file need to create their context, in order of preference: extraction
/// creates the context through one and reads its model, but never provides it a connection string.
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

/// What the design-time factories in C# `text` need to create their context: SQLite is local even when it reads a
/// connection string first (and falls back to `Data Source=:memory:`, say); otherwise reading a connection string, an
/// environment variable, configuration or the factory's arguments is reading one from outside.
pub(super) fn factory_connection(text: &str) -> Connection {
    static LOCAL: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\bUseSqlite\s*[<(]").expect("valid pattern"));
    static READS: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
        regex::Regex::new(r"ConnectionString|\bGetEnvironmentVariable\b|\bIConfiguration\b|\bConfigurationBuilder\b|\bargs\s*\[")
            .expect("valid pattern")
    });
    let source = code(text);
    static NON_RELATIONAL: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\b(?:UseInMemoryDatabase|UseCosmos)\s*[<(]").expect("valid pattern"));
    if LOCAL.is_match(&source) {
        return Connection::Local;
    }
    if NON_RELATIONAL.is_match(&source) {
        return Connection::NonRelational;
    }
    if !READS.is_match(&source) && !NAMED.is_match(text) {
        return Connection::Unread;
    }
    Connection::Read(read_from(text, &source))
}

/// A connection string the code reads by name: `GetConnectionString("Orders")`,
/// `GetEnvironmentVariable("ORDERS_DB")` or `configuration["ConnectionStrings:Orders"]`.
static NAMED: std::sync::LazyLock<regex::Regex> = std::sync::LazyLock::new(|| {
    regex::Regex::new(r#"\b(GetConnectionString|GetEnvironmentVariable)\s*\(\s*"([^"]+)"\s*\)|\[\s*"(ConnectionStrings:[^"]+)"\s*\]"#)
        .expect("valid pattern")
});

/// Where the code reads its connection string from, in words: a configuration key it names (`ConnectionStrings:Orders`,
/// which `ConnectionStrings__Orders` sets from the environment), an environment variable, or the member it reads.
fn read_from(text: &str, source: &str) -> Option<String> {
    static MEMBER: std::sync::LazyLock<regex::Regex> =
        std::sync::LazyLock::new(|| regex::Regex::new(r"\b(?:\w+\??\.)+ConnectionString\b").expect("valid pattern"));
    if let Some(captures) = NAMED.captures(text) {
        return Some(
            match (captures.get(1).map(|call| call.as_str()), captures.get(2), captures.get(3)) {
                (Some("GetEnvironmentVariable"), Some(name), _) => format!("the environment variable {}", name.as_str()),
                (_, Some(name), _) => {
                    let key = format!("ConnectionStrings:{}", name.as_str());
                    format!("the configuration key {key} ({})", key.replace(':', "__"))
                }
                (_, _, Some(key)) => format!("the configuration key {} ({})", key.as_str(), key.as_str().replace(':', "__")),
                _ => return None,
            },
        );
    }
    MEMBER.find(source).map(|member| member.as_str().replace(char::is_whitespace, ""))
}

/// C# `text` with its comments and string and character literals (regular, verbatim, interpolated and raw) blanked,
/// so only declarations are left to match.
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
                code.push(' ');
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
    use super::{context_names, contexts, declaration, declares_context, factory_contexts};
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

    #[test]
    fn a_factory_is_classified_by_the_connection_string_it_needs() {
        use super::{Connection, factory_connection};
        let read = |from: &str| Connection::Read(Some(from.to_owned()));
        assert_eq!(
            factory_connection("o.UseNpgsql(Environment.GetEnvironmentVariable(\"ORDERS_DB\"));"),
            read("the environment variable ORDERS_DB")
        );
        assert_eq!(
            factory_connection("o.UseSqlServer(configuration[\"ConnectionStrings:Orders\"]);"),
            read("the configuration key ConnectionStrings:Orders (ConnectionStrings__Orders)")
        );
        assert_eq!(factory_connection("o.UseNpgsql(args[0]);"), Connection::Read(None));
        // A provider mentioned only in a comment or a string isn't the one it uses.
        assert_eq!(
            factory_connection("// o.UseSqlite(\"Data Source=:memory:\");\no.UseNpgsql(args[0]);"),
            Connection::Read(None)
        );
        assert_eq!(factory_connection("o.UseSqlite(\"Data Source=:memory:\");"), Connection::Local);
        // EF Core's in-memory provider has no relational model to read.
        assert_eq!(factory_connection("o.UseInMemoryDatabase(\"Orders\");"), Connection::NonRelational);
    }
}
