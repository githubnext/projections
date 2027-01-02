//! An `execution.scope` that names globs as well as files and directories (`adapters/*/package.json`,
//! `**/build.gradle.kts`, `packages/features/**/tasker/trigger`): what the extractor may read, exactly, and still right
//! when a matching file or directory is added. Each revision's own files resolve a scope's globs to the paths they
//! match there ([`expand`]), so everything that holds a scope to paths (the extractor's request, the SDKs' read filter,
//! a sparse workspace, `check`'s verification copy and the scope's cache key) reads only those, whichever SDK version an
//! extractor bundles. A path is within a scope when a path it names, or a glob, holds it ([`within`]). Only a path
//! `execution.scope` declares can be a glob ([`Entry`]): one a built-in's input names is that path, brackets and all.

use std::path::Path;

use globset::GlobMatcher;

/// The characters that make a scope's path a glob, as relevance hints write them.
const GLOB_CHARACTERS: &[char] = &['*', '?', '[', '{'];

/// The endings of a glob that hold every path inside the directory the rest of it names, so a subject anchor may name
/// that directory: `notes/**`, `packages/*` and `src/**/*` each hold anything inside theirs.
#[cfg(test)]
const COVERING_ENDINGS: &[&str] = &["/**/*", "/**", "/*"];

/// What a scope whose globs match nothing in a revision names there, unless the revision holds it ([`nothing`]): a path
/// no reader finds, so every reader of the scope reads nothing. An empty list of paths would read as no scope, the
/// whole revision, to Git's pathspecs.
pub const NOTHING: &str = ".projections-scope-matches-nothing";

/// Whether a scope's path is a glob rather than a file or directory.
pub fn is_glob(path: &str) -> bool {
    path.contains(GLOB_CHARACTERS)
}

/// One path of the scope that applies to a definition, repository-relative.
#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Entry {
    /// A file a built-in's input names as a file (a workflow, a document, `obj/[old]/project.assets.json`), taken as
    /// written: it holds only that file, never what is under a directory of the same name, and is never matched as a
    /// glob.
    File(String),
    /// A file or directory taken as written, brackets and all: one a built-in's input names as either (a `drizzle-schema`
    /// `out` folder, a `jpa-schema` source), or the nested project. It holds only itself and what is inside it, and is
    /// never matched as a glob, whether or not the revision holds it.
    Path(String),
    /// A path `execution.scope` declares: a glob when it reads as one ([`is_glob`]), else the file or directory it
    /// names. As a glob, it holds what it matches, and a path of its very text too, where the revision holds one; a
    /// class names a glob character itself, so `notes/[[]ab].md` matches only the file `notes/[ab].md` (and, as any
    /// glob, holds a path spelled `notes/[[]ab].md` too, where the revision holds one).
    Declared(String),
}

impl Entry {
    /// The path as written.
    pub fn as_str(&self) -> &str {
        match self {
            Self::File(path) | Self::Path(path) | Self::Declared(path) => path,
        }
    }

    /// Whether it names the whole revision: a path or folder that resolves to the repository's root. A file that does
    /// names none.
    pub fn is_root(&self) -> bool {
        !matches!(self, Self::File(_)) && self.as_str().is_empty()
    }

    /// Whether it names nothing: a file that resolves to the repository's root.
    pub fn names_nothing(&self) -> bool {
        matches!(self, Self::File(path) if path.is_empty())
    }

    /// Whether it is a glob: a declared path that reads as one.
    pub fn is_glob(&self) -> bool {
        matches!(self, Self::Declared(path) if is_glob(path))
    }

    /// Its glob as a matcher, when it is one that compiles ([`matcher`]).
    fn matcher(&self) -> Option<GlobMatcher> {
        self.is_glob().then(|| matcher(self.as_str())).flatten()
    }
}

impl std::fmt::Display for Entry {
    fn fmt(&self, formatter: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        formatter.write_str(self.as_str())
    }
}

impl std::borrow::Borrow<str> for Entry {
    fn borrow(&self) -> &str {
        self.as_str()
    }
}

/// Written as the path it is, so a scope's JSON is the paths it names.
impl serde::Serialize for Entry {
    fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        serializer.serialize_str(self.as_str())
    }
}

/// `paths` as `execution.scope` declares them ([`Entry::Declared`]).
pub fn declared(paths: &[String]) -> Vec<Entry> {
    paths.iter().cloned().map(Entry::Declared).collect()
}

/// The paths of `scope` as written.
pub fn paths(scope: &[Entry]) -> Vec<String> {
    scope.iter().map(|entry| entry.as_str().to_owned()).collect()
}

/// Whether a scope's path can be one: no `\\` or NUL, and a glob that compiles.
pub fn valid(path: &str) -> bool {
    !path.contains(['\\', '\0']) && (!is_glob(path) || matcher(path).is_some())
}

/// A scope's glob as a matcher: `*` and `?` stay within one path segment, `**` spans any. `None` for a glob that
/// doesn't compile, which then names only the path it is, as one whose alternatives nest past
/// [`projections_extractor_sdk::runner_globs::MAX_ALTERNATES_DEPTH`] (globset would panic compiling some of those).
pub fn matcher(glob: &str) -> Option<GlobMatcher> {
    projections_extractor_sdk::runner_globs::matcher(glob)
}

/// Whether `path` is within `scope` (repository-relative, as `effective_scope` gives it): it is, or is inside, one of
/// its files or directories, or it or a directory holding it matches one of its globs. A glob holds the path of its
/// very text too, as [`expand`] does and as the SDKs check anchors.
pub fn within(scope: &[Entry], path: &str) -> bool {
    scope.iter().any(|entry| within_entry(entry, path))
}

/// Whether `path` is within one scope entry, as the path it names (a declared `db/[tenant]/schema.prisma` is one too),
/// else, when it is a glob, as that glob: see [`within`].
fn within_entry(entry: &Entry, path: &str) -> bool {
    if let Entry::File(file) = entry {
        return path == file;
    }
    if inside(entry.as_str(), path) {
        return true;
    }
    let Some(matcher) = entry.matcher() else {
        return false;
    };
    matcher.is_match(path) || path.match_indices('/').any(|(at, _)| matcher.is_match(&path[..at]))
}

/// Whether `path` is one of `paths` or inside one, each taken as the path it is: a scope as a revision holds it
/// ([`expand`]), whose globs are already resolved, so none of its paths is matched as one.
pub fn holds(paths: &[String], path: &str) -> bool {
    paths.iter().any(|held| inside(held, path))
}

/// Whether `path` is within `scope` (as declared) for a subject anchor, the reference the SDKs' anchor checks port:
/// it is ([`within`]), or it is a directory one of its globs covers ([`covers`]), whose files the revision's listing
/// then holds every one of.
#[cfg(test)]
pub fn holds_anchor(scope: &[String], path: &str) -> bool {
    within(&declared(scope), path) || scope.iter().any(|entry| covers(entry, path))
}

/// Whether the glob `entry` holds everything inside the directory `path`: it ends in one of [`COVERING_ENDINGS`] and
/// the rest of it, as a glob (a path without a wildcard matches only itself), matches `path` (`notes/**` and `notes/*`
/// cover `notes`, `src/**/*.rs` doesn't cover `src`, and neither covers `notesx`).
#[cfg(test)]
fn covers(entry: &str, path: &str) -> bool {
    is_glob(entry)
        && matcher(entry).is_some()
        && COVERING_ENDINGS
            .iter()
            .filter_map(|ending| entry.strip_suffix(ending))
            .any(|rest| matcher(rest).is_some_and(|rest| rest.is_match(path)))
}

/// Whether `path` is strictly inside `directory`, both taken as the paths they name.
fn under(directory: &str, path: &str) -> bool {
    path.strip_prefix(directory).is_some_and(|rest| rest.starts_with('/'))
}

/// Whether `path` is `entry` or inside it, both taken as the paths they name.
fn inside(entry: &str, path: &str) -> bool {
    entry.is_empty() || path == entry || under(entry, path)
}

/// [`NOTHING`], or, should a revision hold a path by that name, a longer one it doesn't.
fn nothing(files: &[String]) -> String {
    let mut name = NOTHING.to_owned();
    while files.iter().any(|file| inside(&name, file)) {
        name.push('-');
    }
    name
}

/// `scope` as the paths a revision whose files are `files` (repository-relative) holds: its files and directories as
/// they are, whether or not the revision holds them, and each glob as the paths it matches there, a directory it
/// matches named once for everything in it rather than file by file. Sorted, each once; a path inside another left
/// out. A path a built-in's input names ([`Entry::Path`], [`Entry::File`]) is never matched as a glob, so one the
/// revision lacks holds nothing of it, and a file one the revision holds as a directory grants nothing. A glob that matches nothing adds nothing, so a scope whose globs all do is [`NOTHING`]: the
/// extractor reads nothing, never everything.
pub fn expand(scope: &[Entry], files: &[String]) -> Vec<String> {
    expand_on(scope, files, &|_| false)
}

/// [`expand`] for a revision on disk, where `directory` says whether a path there is anything but a regular file: a
/// [`Entry::File`] that is (a directory the revision's files are in, or one on disk) grants nothing, so every reader
/// of the resolved scope, which holds what is inside each of its paths, reads nothing under it.
pub fn expand_on(scope: &[Entry], files: &[String], directory: &dyn Fn(&str) -> bool) -> Vec<String> {
    let mut paths: Vec<String> = Vec::new();
    for entry in scope {
        let path = entry.as_str();
        if let Entry::File(file) = entry {
            if !file.is_empty() && !files.iter().any(|listed| under(file, listed)) && !directory(file) {
                paths.push(file.clone());
            }
            continue;
        }
        if !entry.is_glob() {
            paths.push(path.to_owned());
            continue;
        }
        // A glob holds a path of its very text the revision holds, besides what it matches.
        if files.iter().any(|file| inside(path, file)) {
            paths.push(path.to_owned());
        }
        let Some(matcher) = entry.matcher() else { continue };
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
    let held: std::collections::BTreeSet<String> = paths.into_iter().collect();
    // A path inside another is the other's: one of its directories is held too.
    let outermost: Vec<String> = held
        .iter()
        .filter(|path| !path.match_indices('/').any(|(at, _)| held.contains(&path[..at])))
        .cloned()
        .collect();
    if outermost.is_empty() {
        return vec![nothing(files)];
    }
    outermost
}

/// Whether a path (repository-relative) is anything but a regular file at `root`, the revision on disk, when there is
/// one: a directory, a link or a special file there. A path it lacks is none of those.
pub fn irregular_at(root: Option<&Path>) -> impl Fn(&str) -> bool + '_ {
    move |path| root.is_some_and(|root| std::fs::symlink_metadata(root.join(path)).is_ok_and(|stat| !stat.is_file()))
}

/// A resolved `scope` with the build outputs the extractor is given (`{path}`, repository-relative): in its scope (they
/// must be), though Git, which resolved its globs, doesn't hold them.
pub fn with_outputs(scope: &[String], outputs: &[serde_json::Value]) -> Vec<String> {
    let mut paths = scope.to_vec();
    let given = outputs.iter().filter_map(|output| output["path"].as_str());
    paths.extend(given.filter(|path| !holds(scope, path)).map(str::to_owned));
    paths.sort();
    paths
}

#[cfg(test)]
mod corpus;

#[cfg(test)]
mod tests {
    use super::*;

    fn strings(paths: &[&str]) -> Vec<String> {
        paths.iter().map(|path| (*path).to_owned()).collect()
    }

    /// `paths` as `execution.scope` declares them.
    fn scope_of(paths: &[&str]) -> Vec<Entry> {
        declared(&strings(paths))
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
            expand(&scope_of(&["jsr.json", "adapters/*/package.json", "src/*.ts"]), &files),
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
            expand(&scope_of(&["settings.gradle.kts", "**/build.gradle.kts"]), &files),
            strings(&["app/build.gradle.kts", "core/data/build.gradle.kts", "settings.gradle.kts"])
        );
        // cal.com: a directory a glob matches is named once, and holds everything in it.
        assert_eq!(
            expand(&scope_of(&["packages/features/**/tasker/trigger"]), &files),
            strings(&["packages/features/billing/tasker/trigger", "packages/features/mail/tasker/trigger"])
        );
        // A glob that matches nothing reads nothing; a path inside another is the other's.
        assert_eq!(expand(&scope_of(&["**/*.kt"]), &files), [NOTHING]);
        assert_eq!(expand(&scope_of(&["src", "src/*.ts"]), &files), strings(&["src"]));
        // Paths it resolves to are taken as named, brackets and all: `src/[id]` holds nothing of `src/i`.
        let routes = strings(&["src/[id]/page.tsx", "src/i/page.tsx", "db/[tenant]/schema.prisma"]);
        assert_eq!(
            expand(&scope_of(&["src/*/page.tsx"]), &routes),
            strings(&["src/[id]/page.tsx", "src/i/page.tsx"])
        );
        // A declared path names one with glob characters by putting each in a class.
        assert_eq!(
            expand(&scope_of(&["db/[[]tenant]/schema.prisma"]), &routes),
            strings(&["db/[tenant]/schema.prisma"])
        );
        assert!(within(&scope_of(&["db/[[]tenant]/schema.prisma"]), "db/[tenant]/schema.prisma"));
        // Matching nothing names a path the revision doesn't hold.
        let held = strings(&[NOTHING]);
        assert_eq!(expand(&scope_of(&["**/*.kt"]), &held), [format!("{NOTHING}-")]);
    }

    #[test]
    fn a_path_a_built_in_names_is_only_that_path_whether_or_not_the_revision_holds_it() {
        let files = strings(&["obj/o/project.assets.json", "db/[tenant]/schema.prisma", "db/t/schema.prisma"]);
        let named = |path: &str| [Entry::Path(path.to_owned())];
        // Missing, it holds none of the revision's files, though as a glob it would match one.
        let missing = named("obj/[old]/project.assets.json");
        let held = expand(&missing, &files);
        assert_eq!(held, strings(&["obj/[old]/project.assets.json"]));
        assert!(!within(&missing, "obj/o/project.assets.json"));
        assert!(!holds(&held, "obj/o/project.assets.json"));
        // Held, it is that path, and holds nothing its glob would.
        let schema = named("db/[tenant]/schema.prisma");
        assert_eq!(expand(&schema, &files), strings(&["db/[tenant]/schema.prisma"]));
        assert!(within(&schema, "db/[tenant]/schema.prisma") && !within(&schema, "db/t/schema.prisma"));
        // Declared, the same path is a glob where the revision lacks it.
        assert_eq!(
            expand(&scope_of(&["obj/[old]/project.assets.json"]), &files),
            strings(&["obj/o/project.assets.json"])
        );
    }

    #[test]
    fn a_file_a_built_in_names_holds_only_that_file() {
        let file = [Entry::File("openapi.yaml".to_owned())];
        assert!(within(&file, "openapi.yaml"));
        assert!(!within(&file, "openapi.yaml/paths.yaml"));
        // Held as a file, it is that file; held as a directory, it grants nothing.
        assert_eq!(expand(&file, &strings(&["openapi.yaml", "src/a.ts"])), strings(&["openapi.yaml"]));
        let directory = strings(&["openapi.yaml/paths.yaml", "src/a.ts"]);
        let held = expand(&file, &directory);
        assert_eq!(held, [NOTHING]);
        assert!(directory.iter().all(|path| !holds(&held, path)));
        // Missing from the revision's files, it stays, unless the revision on disk holds something else by its name.
        assert_eq!(expand(&file, &strings(&["src/a.ts"])), strings(&["openapi.yaml"]));
        assert_eq!(expand_on(&file, &strings(&["src/a.ts"]), &|path| path == "openapi.yaml"), [NOTHING]);
        // A folder a built-in names holds what is in it.
        let folder = [Entry::Path("drizzle".to_owned())];
        assert!(within(&folder, "drizzle/0001_init.sql"));
        assert_eq!(expand(&folder, &strings(&["drizzle/0001_init.sql"])), strings(&["drizzle"]));
    }

    #[test]
    fn only_a_regular_file_on_disk_is_one() {
        let root = tempfile::tempdir().unwrap();
        std::fs::write(root.path().join("file.json"), "{}").unwrap();
        std::fs::create_dir(root.path().join("folder.json")).unwrap();
        let irregular = irregular_at(Some(root.path()));
        assert!(!irregular("file.json") && !irregular("missing.json"));
        assert!(irregular("folder.json"));
        assert!(!irregular_at(None)("folder.json"));
    }

    #[test]
    fn a_declared_glob_matches_though_the_revision_holds_a_path_of_its_text() {
        let files = strings(&["notes/[ab].md", "notes/a.md", "notes/b.md"]);
        // It holds what it matches, and the path of its text too.
        let glob = scope_of(&["notes/[ab].md"]);
        assert_eq!(expand(&glob, &files), strings(&["notes/[ab].md", "notes/a.md", "notes/b.md"]));
        assert!(within(&glob, "notes/a.md") && within(&glob, "notes/[ab].md"));
        // Its classes name the file of that text.
        let escaped = scope_of(&["notes/[[]ab].md"]);
        assert!(valid("notes/[[]ab].md"));
        assert_eq!(expand(&escaped, &files), strings(&["notes/[ab].md"]));
        assert!(within(&escaped, "notes/[ab].md") && !within(&escaped, "notes/a.md"));
        // Like any glob, it holds a path of its own spelling too, where the revision holds one.
        let spelled = strings(&["notes/[ab].md", "notes/[[]ab].md", "notes/a.md"]);
        assert_eq!(expand(&escaped, &spelled), strings(&["notes/[[]ab].md", "notes/[ab].md"]));
    }

    #[test]
    fn a_path_is_within_a_scope_by_its_paths_or_globs() {
        let scope = scope_of(&["jsr.json", "adapters/*/package.json", "packages/features/**/tasker/trigger"]);
        assert!(within(&scope, "jsr.json"));
        assert!(within(&scope, "adapters/node/package.json"));
        assert!(!within(&scope, "adapters/node/src/index.ts"));
        assert!(within(&scope, "packages/features/new/tasker/trigger/run.ts"));
        assert!(!within(&scope, "packages/features/new/index.ts"));
        assert!(within(&scope_of(&["src"]), "src/a/b.ts"));
        // Build outputs the extractor is given join the paths its globs matched.
        let outputs = [
            serde_json::json!({"path": "ignored/report.txt"}),
            serde_json::json!({"path": "src/x.ts"}),
        ];
        assert_eq!(with_outputs(&strings(&["src"]), &outputs), strings(&["ignored/report.txt", "src"]));
        assert!(!within(&scope_of(&["src"]), "srcs/a.ts"));
    }

    #[test]
    fn alternatives_nested_too_deep_name_only_the_path_they_are() {
        let nested = |depth: usize| format!("{}x{}", "{a,".repeat(depth), "}".repeat(depth));
        let files = strings(&["a", "x", "y"]);
        let deepest = nested(projections_extractor_sdk::runner_globs::MAX_ALTERNATES_DEPTH);
        assert!(valid(&deepest));
        let deepest = [Entry::Declared(deepest)];
        assert_eq!(expand(&deepest, &files), strings(&["a", "x"]));
        assert!(within(&deepest, "x/y.txt"));
        // One deeper, globset would panic compiling it: a definition can't declare it, and it matches only itself.
        let past = nested(projections_extractor_sdk::runner_globs::MAX_ALTERNATES_DEPTH + 1);
        assert!(!valid(&past));
        let entry = [Entry::Declared(past.clone())];
        assert_eq!(expand(&entry, &files), [NOTHING]);
        assert_eq!(expand(&entry, std::slice::from_ref(&past)), std::slice::from_ref(&past));
        assert!(!within(&entry, "x") && within(&entry, &past));
        assert!(!holds_anchor(std::slice::from_ref(&past), "a"));
    }
}
