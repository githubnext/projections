//! An `execution.scope` that names globs as well as files and directories (`adapters/*/package.json`,
//! `**/build.gradle.kts`, `packages/features/**/tasker/trigger`): what the extractor may read, exactly, and still right
//! when a matching file or directory is added. Each revision's own files resolve a scope's globs to the paths they
//! match there ([`expand`]), so everything that holds a scope to paths (the extractor's request, the SDKs' read filter,
//! a sparse workspace, `check`'s verification copy and the scope's cache key) reads only those, whichever SDK version an
//! extractor bundles. A path is within a scope when a path it names, or a glob, holds it ([`within`]).

use globset::{Glob, GlobBuilder, GlobMatcher};

/// The characters that make a scope's path a glob, as relevance hints write them.
const GLOB_CHARACTERS: &[char] = &['*', '?', '[', '{'];

/// What a scope whose globs match nothing in a revision names there: a path no revision holds, so every reader of the
/// scope reads nothing. An empty list of paths would read as no scope, the whole revision, to Git's pathspecs.
pub const NOTHING: &str = ".projections-scope-matches-nothing";

/// Whether a scope's path is a glob rather than a file or directory.
pub fn is_glob(path: &str) -> bool {
    path.contains(GLOB_CHARACTERS)
}

/// Whether a scope's path can be one: no `\\` or NUL, and a glob that compiles.
pub fn valid(path: &str) -> bool {
    !path.contains(['\\', '\0']) && (!is_glob(path) || matcher(path).is_some())
}

/// A scope's glob as a matcher: `*` and `?` stay within one path segment, `**` spans any.
pub fn matcher(glob: &str) -> Option<GlobMatcher> {
    GlobBuilder::new(glob)
        .literal_separator(true)
        .build()
        .ok()
        .map(|glob: Glob| glob.compile_matcher())
}

/// Whether `path` is within `scope` (repository-relative, as `effective_scope` gives it): it is, or is inside, one of
/// its files or directories, or it or a directory holding it matches one of its globs.
pub fn within(scope: &[String], path: &str) -> bool {
    scope.iter().any(|entry| within_entry(entry, path))
}

/// Whether `path` is within one scope entry: see [`within`].
fn within_entry(entry: &str, path: &str) -> bool {
    if !is_glob(entry) {
        return entry.is_empty() || path == entry || path.strip_prefix(entry).is_some_and(|rest| rest.starts_with('/'));
    }
    let Some(matcher) = matcher(entry) else {
        return false;
    };
    matcher.is_match(path) || path.match_indices('/').any(|(at, _)| matcher.is_match(&path[..at]))
}

/// `scope` as the paths a revision whose files are `files` (repository-relative) holds: its files and directories as
/// they are, and each glob as the paths it matches there, a directory it matches named once for everything in it
/// rather than file by file. Sorted, each once; a path inside another left out. A glob that matches nothing adds
/// nothing, so a scope whose globs all do is [`NOTHING`]: the extractor reads nothing, never everything.
pub fn expand(scope: &[String], files: &[String]) -> Vec<String> {
    let mut paths: Vec<String> = scope.iter().filter(|entry| !is_glob(entry)).cloned().collect();
    for glob in scope.iter().filter(|entry| is_glob(entry)) {
        let Some(matcher) = matcher(glob) else { continue };
        for file in files {
            // The outermost directory holding it that matches, else the file itself.
            let directory = file
                .match_indices('/')
                .map(|(at, _)| &file[..at])
                .find(|directory| matcher.is_match(directory));
            if let Some(matched) = directory.or_else(|| matcher.is_match(file).then_some(file.as_str())) {
                paths.push(matched.to_owned());
            }
        }
    }
    paths.sort();
    paths.dedup();
    let outermost: Vec<String> = paths
        .iter()
        .filter(|path| !paths.iter().any(|other| other != *path && within_entry(other, path)))
        .cloned()
        .collect();
    if outermost.is_empty() {
        return vec![NOTHING.to_owned()];
    }
    outermost
}

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| (*path).to_owned()).collect()
    }

    #[test]
    fn a_scopes_globs_resolve_to_the_paths_a_revision_holds() {
        let files = strings(&[
            "adapters/bun/package.json",
            "adapters/bun/src/index.ts",
            "adapters/deno/package.json",
            "app/build.gradle.kts",
            "core/data/build.gradle.kts",
            "jsr.json",
            "packages/features/billing/tasker/trigger/run.ts",
            "packages/features/billing/tasker/trigger/nested/deep.ts",
            "packages/features/mail/tasker/trigger/send.ts",
            "packages/features/mail/index.ts",
            "settings.gradle.kts",
            "src/index.ts",
            "src/hono.ts",
            "src/router/index.ts",
        ]);
        // hono: files matched one by one, and plain paths as they are.
        assert_eq!(
            expand(&strings(&["jsr.json", "adapters/*/package.json", "src/*.ts"]), &files),
            strings(&[
                "adapters/bun/package.json",
                "adapters/deno/package.json",
                "jsr.json",
                "src/hono.ts",
                "src/index.ts"
            ])
        );
        // nowinandroid: `**` at any depth, the root's included.
        assert_eq!(
            expand(&strings(&["settings.gradle.kts", "**/build.gradle.kts"]), &files),
            strings(&["app/build.gradle.kts", "core/data/build.gradle.kts", "settings.gradle.kts"])
        );
        // cal.com: a directory a glob matches is named once, and holds everything in it.
        assert_eq!(
            expand(&strings(&["packages/features/**/tasker/trigger"]), &files),
            strings(&["packages/features/billing/tasker/trigger", "packages/features/mail/tasker/trigger"])
        );
        // A glob that matches nothing reads nothing; a path inside another is the other's.
        assert_eq!(expand(&strings(&["**/*.kt"]), &files), [NOTHING]);
        assert_eq!(expand(&strings(&["src", "src/*.ts"]), &files), strings(&["src"]));
    }

    #[test]
    fn a_path_is_within_a_scope_by_its_paths_or_globs() {
        let scope = strings(&["jsr.json", "adapters/*/package.json", "packages/features/**/tasker/trigger"]);
        assert!(within(&scope, "jsr.json"));
        assert!(within(&scope, "adapters/node/package.json"));
        assert!(!within(&scope, "adapters/node/src/index.ts"));
        assert!(within(&scope, "packages/features/new/tasker/trigger/run.ts"));
        assert!(!within(&scope, "packages/features/new/index.ts"));
        assert!(within(&strings(&["src"]), "src/a/b.ts"));
        assert!(!within(&strings(&["src"]), "srcs/a.ts"));
    }
}
