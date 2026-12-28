//! Which Java and Kotlin sources `projections explore` proposes `jpa-schema` for, read without Java, so explore needn't
//! run its program: those discovery scans ([`discovers`]) that annotate a type with JPA's `@Entity`
//! ([`declares_entity`]). A cheap check of the source's
//! tokens, less precise than the extraction, which decides: comments and literals are skipped and an annotation is
//! JPA's `@Entity` only when it's written qualified or imported from `javax.persistence` or `jakarta.persistence`, but
//! only a type of the file itself named `Entity` is seen to take the name from a wildcard import.

/// Whether discovery scans `path`, a `.java` or `.kt` file outside test source sets, as the program's discovery does.
pub fn discovers(path: &str) -> bool {
    (path.ends_with(".java") || path.ends_with(".kt")) && !test_source(path)
}

/// Whether `path` is in a test source set (`src/test`, `src/testFixtures`, `src/integrationTest`) or a `test` or `tests`
/// directory.
fn test_source(path: &str) -> bool {
    let directories = path.rsplit_once('/').map_or("", |(directories, _)| directories);
    directories
        .split('/')
        .any(|part| matches!(part, "test" | "tests" | "testFixtures") || part.ends_with("Test"))
}

/// The packages whose `Entity` is JPA's.
const PERSISTENCE: [&str; 2] = ["javax.persistence", "jakarta.persistence"];

/// Whether a Java or Kotlin source (a Kotlin one by its `path`'s extension) annotates a type with JPA's `@Entity`.
pub fn declares_entity(path: &str, source: &str) -> bool {
    if !source.contains("Entity") || !PERSISTENCE.iter().any(|package| source.contains(package)) {
        return false;
    }
    let tokens = tokens(source, path.ends_with(".kt"));
    let imports = imports(&tokens);
    let explicit = |name: &str| imports.iter().find(|import| import.name == name && !import.wildcard);
    // An explicit import, then a type of the file, take a simple name before a wildcard import does.
    let declares_its_own = tokens
        .windows(2)
        .any(|pair| matches!(pair[0], "class" | "interface" | "enum" | "record" | "object") && pair[1] == "Entity");
    let wildcard = imports
        .iter()
        .any(|import| import.wildcard && PERSISTENCE.contains(&import.path.as_str()));
    annotations(&tokens).iter().any(|annotation| match annotation.rsplit_once('.') {
        Some((package, "Entity")) => PERSISTENCE.contains(&package),
        Some(_) => false,
        None => match explicit(annotation) {
            Some(import) => PERSISTENCE.iter().any(|package| import.path == format!("{package}.Entity")),
            None => annotation == "Entity" && wildcard && !declares_its_own,
        },
    })
}

/// An import: the name it brings into scope (a Kotlin alias's, else the last part), what it imports, and whether it
/// imports every name of a package (`.*`), whose path is then the package.
struct Import {
    name: String,
    path: String,
    wildcard: bool,
}

/// The source's imports.
fn imports(tokens: &[&str]) -> Vec<Import> {
    let mut found = Vec::new();
    for (index, _) in tokens.iter().enumerate().filter(|(_, token)| **token == "import") {
        let mut at = index + 1;
        if tokens.get(at) == Some(&"static") {
            at += 1;
        }
        let (path, next) = qualified(tokens, at);
        let wildcard = tokens.get(next) == Some(&".") && tokens.get(next + 1) == Some(&"*");
        let alias = (!wildcard && tokens.get(next) == Some(&"as"))
            .then(|| tokens.get(next + 1))
            .flatten();
        if path.is_empty() {
            continue;
        }
        let name = match alias {
            Some(alias) => (*alias).to_owned(),
            None => path.rsplit('.').next().unwrap_or_default().to_owned(),
        };
        found.push(Import { name, path, wildcard });
    }
    found
}

/// The names of the source's annotations, as written (`Entity`, `jakarta.persistence.Entity`), past a Kotlin use-site
/// target (`@field:Column`).
fn annotations(tokens: &[&str]) -> Vec<String> {
    let mut found = Vec::new();
    for (index, _) in tokens.iter().enumerate().filter(|(_, token)| **token == "@") {
        let (mut name, next) = qualified(tokens, index + 1);
        if tokens.get(next) == Some(&":") {
            name = qualified(tokens, next + 1).0;
        }
        if !name.is_empty() {
            found.push(name);
        }
    }
    found
}

/// The dotted name starting at `tokens[at]`, and the index after it: empty when no name starts there.
fn qualified(tokens: &[&str], mut at: usize) -> (String, usize) {
    let mut name = String::new();
    while let Some(part) = tokens.get(at).filter(|token| identifier(token)) {
        name.push_str(part);
        if tokens.get(at + 1) == Some(&".") && tokens.get(at + 2).is_some_and(|token| identifier(token)) {
            name.push('.');
            at += 2;
        } else {
            return (name, at + 1);
        }
    }
    (name, at)
}

/// Whether `token` is a name.
fn identifier(token: &str) -> bool {
    token
        .chars()
        .next()
        .is_some_and(|first| first.is_alphabetic() || first == '_' || first == '$')
}

/// The source's names and punctuation, one character each, without its whitespace, comments and literals: Java's and
/// Kotlin's comments (Kotlin's nest), strings, text blocks, raw strings and characters.
fn tokens(source: &str, kotlin: bool) -> Vec<&str> {
    let bytes = source.as_bytes();
    let mut found = Vec::new();
    let mut at = 0;
    while at < bytes.len() {
        let rest = &source[at..];
        let character = rest.chars().next().unwrap_or_default();
        if rest.starts_with("//") {
            at += rest.find('\n').unwrap_or(rest.len());
        } else if rest.starts_with("/*") {
            at += block_comment(rest, kotlin);
        } else if let Some(block) = rest.strip_prefix("\"\"\"") {
            at += block.find("\"\"\"").map_or(rest.len(), |end| end + 6);
        } else if character == '"' || character == '\'' {
            at += quoted(rest, character);
        } else if character.is_alphanumeric() || character == '_' || character == '$' {
            let end = rest
                .find(|next: char| !(next.is_alphanumeric() || next == '_' || next == '$'))
                .unwrap_or(rest.len());
            found.push(&rest[..end]);
            at += end;
        } else {
            if !character.is_whitespace() {
                found.push(&rest[..character.len_utf8()]);
            }
            at += character.len_utf8();
        }
    }
    found
}

/// The length of the block comment `rest` starts with, through its end, or the rest when it doesn't end: Kotlin's
/// nest.
fn block_comment(rest: &str, kotlin: bool) -> usize {
    let mut depth = 0;
    let mut at = 0;
    while at < rest.len() {
        if rest[at..].starts_with("/*") && (depth == 0 || kotlin) {
            depth += 1;
            at += 2;
        } else if rest[at..].starts_with("*/") {
            depth -= 1;
            at += 2;
            if depth == 0 {
                return at;
            }
        } else {
            at += rest[at..].chars().next().map_or(1, char::len_utf8);
        }
    }
    rest.len()
}

/// The length of the string or character literal `rest` starts with, opened by `quote`, through its closing quote, or
/// to the end of its line when it isn't closed.
fn quoted(rest: &str, quote: char) -> usize {
    let mut characters = rest.char_indices().skip(1);
    while let Some((at, character)) = characters.next() {
        if character == '\\' {
            characters.next();
        } else if character == quote {
            return at + 1;
        } else if character == '\n' {
            return at;
        }
    }
    rest.len()
}

#[cfg(test)]
mod tests;
