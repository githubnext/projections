//! Which `composer.json` files are projects, and where a path repository's directories are.

/// The file Composer reads a package's manifest from.
pub(crate) const MANIFEST: &str = "composer.json";

/// Directories whose manifests aren't the repository's projects: installed dependencies (Composer's default
/// `vendor-dir`, and npm's) and test fixtures, which hold manifests of packages a test builds (Symfony's
/// `Tests/Fixtures`, say).
const IGNORED: [&str; 6] = ["vendor", "node_modules", "fixtures", "Fixtures", "__fixtures__", "testdata"];

/// Whether `path` (relative to the extractor's root) is inside a directory whose manifests aren't projects
/// ([`IGNORED`]).
pub(crate) fn ignored(path: &str) -> bool {
    let mut segments: Vec<&str> = path.split('/').collect();
    segments.pop();
    segments.iter().any(|segment| IGNORED.contains(segment))
}

/// `relative` (a path repository's `url`) resolved against `directory` (a project's, empty for the root), with `.` and
/// `..` segments applied: `None` when it is absolute, names a home directory or a URL, or leaves the root. The root
/// itself is the empty path.
pub(crate) fn join(directory: &str, relative: &str) -> Option<String> {
    if relative.starts_with('/') || relative.starts_with('~') || relative.contains(':') || relative.contains('\\') {
        return None;
    }
    let mut parts: Vec<&str> = directory.split('/').filter(|part| !part.is_empty()).collect();
    for part in relative.split('/') {
        match part {
            "" | "." => {}
            ".." => {
                parts.pop()?;
            }
            _ => parts.push(part),
        }
    }
    Some(parts.join("/"))
}

/// The characters that make a path repository's `url` a glob of directories (`packages/*`) rather than one.
const GLOB_CHARACTERS: [char; 4] = ['*', '?', '[', '{'];

/// Whether a path repository's resolved `url` is a glob.
pub(crate) fn is_glob(url: &str) -> bool {
    url.contains(GLOB_CHARACTERS)
}

/// Brace expansions read from one path repository's `url` at most: each `{a,b}` group multiplies them, so a URL of many
/// groups stops here rather than spell out every combination. Composer's own globs hold a handful.
const MOST_EXPANSIONS: usize = 256;

/// `pattern`'s brace alternatives expanded (`packages/{billing,support}` is two patterns), as PHP's `glob` with
/// `GLOB_BRACE`, which Composer's path repositories use, expands them, the first group first; at most `most` of them
/// ([`MOST_EXPANSIONS`]), so the work is bounded however many groups it writes.
fn expand(pattern: &str, most: usize) -> Vec<String> {
    let Some(open) = pattern.find('{') else {
        return vec![pattern.to_owned()];
    };
    let mut depth = 0;
    let close = pattern[open..].char_indices().find_map(|(at, character)| {
        match character {
            '{' => depth += 1,
            '}' => depth -= 1,
            _ => {}
        }
        (depth == 0).then_some(open + at)
    });
    let Some(close) = close else {
        return vec![pattern.to_owned()];
    };
    let (head, body, tail) = (&pattern[..open], &pattern[open + 1..close], &pattern[close + 1..]);
    let mut alternatives = vec![];
    let (mut depth, mut start) = (0, 0);
    for (at, character) in body.char_indices() {
        match character {
            '{' => depth += 1,
            '}' => depth -= 1,
            ',' if depth == 0 => {
                alternatives.push(&body[start..at]);
                start = at + 1;
            }
            _ => {}
        }
    }
    alternatives.push(&body[start..]);
    let mut expanded = vec![];
    for alternative in alternatives {
        let remaining = most - expanded.len();
        if remaining == 0 {
            break;
        }
        expanded.extend(expand(&format!("{head}{alternative}{tail}"), remaining));
    }
    expanded
}

/// Whether one path segment matches one glob segment as PHP's `glob` (`fnmatch`) reads it: `*` any characters, `?`
/// one, `[abc]`, `[a-z]` and `[!abc]` (or `[^abc]`) one of a set; anything else itself.
fn segment(pattern: &[char], name: &[char]) -> bool {
    match pattern.split_first() {
        None => name.is_empty(),
        Some(('*', rest)) => (0..=name.len()).any(|skip| segment(rest, &name[skip..])),
        Some(('?', rest)) => !name.is_empty() && segment(rest, &name[1..]),
        Some(('[', rest)) if rest.contains(&']') => {
            let Some((first, others)) = name.split_first() else {
                return false;
            };
            let negated = matches!(rest.first(), Some('!' | '^'));
            let set = &rest[usize::from(negated)..];
            // A `]` first in the set is a member, not its end.
            let end = set.iter().skip(1).position(|character| *character == ']').map(|at| at + 1);
            let Some(end) = end.filter(|_| !set.is_empty()) else {
                return false;
            };
            let members = &set[..end];
            let mut found = false;
            let mut index = 0;
            while index < members.len() {
                if index + 2 < members.len() && members[index + 1] == '-' {
                    found |= (members[index]..=members[index + 2]).contains(first);
                    index += 3;
                } else {
                    found |= members[index] == *first;
                    index += 1;
                }
            }
            found != negated && segment(&set[end + 1..], others)
        }
        Some((literal, rest)) => name.first() == Some(literal) && segment(rest, &name[1..]),
    }
}

/// Whether `directory` matches a path repository's resolved `url` glob, segment by segment, as Composer's path
/// repository finds its directories (PHP's `glob` with braces): a `*` never crosses a `/`. Only the first
/// [`MOST_EXPANSIONS`] brace expansions are tried.
pub(crate) fn glob_matches(pattern: &str, directory: &str) -> bool {
    expand(pattern, MOST_EXPANSIONS).iter().any(|pattern| {
        let patterns: Vec<&str> = pattern.split('/').collect();
        let names: Vec<&str> = directory.split('/').collect();
        patterns.len() == names.len()
            && patterns.iter().zip(&names).all(|(pattern, name)| {
                let (pattern, name): (Vec<char>, Vec<char>) = (pattern.chars().collect(), name.chars().collect());
                segment(&pattern, &name)
            })
    })
}

/// A project directory as its data and ID name it: `.` for the root.
pub(crate) fn shown(directory: &str) -> &str {
    if directory.is_empty() { "." } else { directory }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn dependencies_and_fixtures_hold_no_projects() {
        assert!(ignored("vendor/laravel/framework/composer.json"));
        assert!(ignored("src/Symfony/Component/Console/Tests/Fixtures/app/composer.json"));
        assert!(ignored("tools/node_modules/x/composer.json"));
        assert!(!ignored("composer.json"));
        assert!(!ignored("src/Illuminate/Support/composer.json"));
        assert!(!ignored("vendor.json"));
    }

    #[test]
    fn path_repositories_resolve_inside_the_repository_only() {
        assert_eq!(join("", "packages/*").as_deref(), Some("packages/*"));
        assert_eq!(join("apps/shop", "../../packages/billing").as_deref(), Some("packages/billing"));
        assert_eq!(join("apps/shop", "./").as_deref(), Some("apps/shop"));
        assert_eq!(join("apps", "../..").as_deref(), None);
        assert_eq!(join("", "/opt/packages/x"), None);
        assert_eq!(join("", "~/code/x"), None);
        assert!(is_glob("packages/*") && !is_glob("packages/billing"));
    }

    #[test]
    fn path_globs_match_as_php_s_glob_does() {
        assert!(glob_matches("packages/*", "packages/billing"));
        assert!(!glob_matches("packages/*", "packages/billing/sub"));
        assert!(glob_matches("packages/[ab]*", "packages/billing"));
        assert!(!glob_matches("packages/[ab]*", "packages/catalog"));
        assert!(glob_matches("packages/[!c]*", "packages/billing"));
        assert!(glob_matches("packages/[a-c]atalog", "packages/catalog"));
        assert!(glob_matches("packages/{billing,support}", "packages/support"));
        assert!(glob_matches("src/*/{Http,Queue}", "src/Foundation/Queue"));
        assert!(glob_matches("packages/bil?ing", "packages/billing"));
    }

    #[test]
    fn brace_expansion_stops_at_its_bound() {
        let many = "{a,b}".repeat(30);
        assert_eq!(expand(&many, MOST_EXPANSIONS).len(), MOST_EXPANSIONS);
        assert!(glob_matches(&format!("packages/{many}"), &format!("packages/{}", "a".repeat(30))));
    }
}
