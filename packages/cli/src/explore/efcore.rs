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
/// (`where T : DbContext`) or `DbContextOptions` isn't one.
fn declaration() -> regex::Regex {
    regex::Regex::new(
        r"\bclass\s+\w+\s*(?:<[^>{;]*>)?\s*(?:\([^){;]*\))?\s*:\s*(?:global::)?(?:\w+\.)*(?:\w*DbContext|IdentityUserContext)\b",
    )
    .expect("valid pattern")
}

fn declares_context(class: &regex::Regex, text: &str) -> bool {
    text.contains("Context") && class.is_match(text)
}

#[cfg(test)]
mod tests {
    use super::{contexts, declaration, declares_context};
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
        ] {
            assert!(declares_context(&class, text), "{text}");
        }
        for text in [
            "public class Repository<T> where T : DbContext {}",
            "public class Options : DbContextOptionsBuilder {}",
            "services.AddDbContext<DatabaseContext>();",
            "public class AppDbContextFactory : IDesignTimeDbContextFactory<AppDbContext> {}",
            "public partial class Initial : Migration {}",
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
}
