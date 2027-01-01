//! What a saved extraction's provenance says the run left out or relied on (its limitations), in the CLI's own words
//! (decision 0222): each limitation is a message of the CLI's English catalog, `messages/en.json`, with its English
//! formatted from that catalog. Provenance records each twice while the string list is replaced in three steps
//! (docs/maintainers/schema-publishing.md#replacing-a-field): as its English in `limitations`, and as `{message, words}`
//! in `limitationEntries`, whose words hosts say in the viewer's language.

use projections_engine::messages::{Catalog, Message};
use projections_engine::{message_catalog, message_json};
use serde_json::{Value, json};
use std::sync::OnceLock;

mod read;
#[cfg(test)]
mod tests;

pub use read::supplied_output as supplied_output_of;

/// The CLI's English catalog: MessageFormat 2 sources by message ID.
pub(crate) const CATALOG: &str = include_str!("../../messages/en.json");

/// How the extractor was isolated: in a container, or not at all (`isolation`).
pub(crate) const ISOLATION: &str = "cli.isolation";
/// That the run installs and pins no external toolchain.
pub(crate) const TOOLCHAINS_NOT_PINNED: &str = "cli.toolchains-not-pinned";
/// Extractor output supplied in a file, named by `file`: nothing ran.
pub(crate) const SUPPLIED_OUTPUT: &str = "cli.supplied-output";
/// How the revision was materialized: a commit's blobs, or a capture of the working tree (`revision`).
pub(crate) const MATERIALIZED: &str = "cli.materialized";
/// Submodules and special entries `git archive` omits.
pub(crate) const SKIPPED_ENTRIES: &str = "cli.skipped-entries";
/// Paths whose names this platform can't write.
pub(crate) const UNWRITABLE_PATHS: &str = "cli.unwritable-paths";
/// An extractor that reads only files (`access: files`), so nothing was prepared.
pub(crate) const FILES_ACCESS: &str = "cli.files-access";
/// An input that changed while the extractor ran (`changed`), which makes the extraction stale.
pub(crate) const CHANGED_WHILE_RUNNING: &str = "cli.changed-while-running";
/// Prepare steps that didn't run without `--trust`.
pub(crate) const UNPREPARED: &str = "cli.unprepared";
/// The links and special files a link-free copy left out.
pub(crate) const LINK_FREE_OMITTED: &str = "cli.link-free-omitted";
/// A run that borrowed the working tree's installed packages, so isn't cached.
pub(crate) const LENT_NOT_CACHED: &str = "cli.lent-not-cached";
/// The working tree's packages lent beside the `node_modules` a commit tracks files in.
pub(crate) const LENT_BESIDE: &str = "cli.lent-beside";
/// Installed packages that couldn't be linked into the copy.
pub(crate) const LENT_LINKS_FAILED: &str = "cli.lent-links-failed";
/// Installed packages whose imports of workspace packages resolve from the working tree.
pub(crate) const LENT_TRANSITIVE: &str = "cli.lent-transitive";
/// Installed packages that are the repository's own source the copy doesn't hold.
pub(crate) const LENT_UNHELD: &str = "cli.lent-unheld";
/// Workspace packages whose executables run the working tree's source.
pub(crate) const LENT_EXECUTABLES: &str = "cli.lent-executables";
/// `node_modules` an earlier run left in directories the commit tracks files in, removed.
pub(crate) const RETAINED_CLEARED: &str = "cli.retained-cleared";
/// A leased workspace's own installs, kept from an earlier run.
pub(crate) const RETAINED_KEPT: &str = "cli.retained-kept";
/// A commit read from its Git objects.
pub(crate) const GIT_OBJECTS: &str = "cli.git-objects";
/// An extraction in place: in the working tree, a clean checkout, or one with untracked files (`checkout`).
pub(crate) const IN_PLACE: &str = "cli.in-place";
/// An extraction in a workspace Projections owns, of a `strategy`.
pub(crate) const WORKSPACE: &str = "cli.workspace";
/// Build outputs read from disk.
pub(crate) const BUILD_OUTPUTS_READ: &str = "cli.build-outputs-read";
/// An extraction from the scope alone, to verify it.
pub(crate) const SCOPE_ALONE: &str = "cli.scope-alone";
/// An extraction run from a copy of the definition's own files, to verify it.
pub(crate) const OWN_FILES: &str = "cli.own-files";
/// A warning the extractor reported, in its own words (`warning`).
pub(crate) const EXTRACTOR_WARNED: &str = "cli.extractor-warned";
/// The commit's own Node packages, installed in the workspace.
pub(crate) const INSTALLED_OWN: &str = "cli.installed-own";
/// Installing the commit's own Node packages failed, so the working tree's were borrowed.
pub(crate) const INSTALL_FAILED: &str = "cli.install-failed";
/// The extractor held fixed (`--hold-extractor`) over a commit whose lockfiles differ.
pub(crate) const EXTRACTOR_HELD: &str = "cli.extractor-held";
/// Dependencies borrowed from a working tree whose lockfiles differ, and what to do (`remedy`).
pub(crate) const DEPENDENCIES_BORROWED: &str = "cli.dependencies-borrowed";
/// Dependencies borrowed from a working tree whose lockfiles match.
pub(crate) const LOCKFILES_MATCH: &str = "cli.lockfiles-match";
/// A sparse workspace without a declared scope, so a full worktree.
pub(crate) const SPARSE_WITHOUT_SCOPE: &str = "cli.sparse-without-scope";
/// A stale `index.lock` removed from a leased workspace.
pub(crate) const STALE_INDEX_LOCK: &str = "cli.stale-index-lock";
/// A checkout that couldn't be cloned copy-on-write, with the `error`.
pub(crate) const CLONE_FALLBACK: &str = "cli.clone-fallback";
/// A revision too large to copy whole: over its file count or its size (`over`).
pub(crate) const TOO_LARGE_TO_COPY: &str = "cli.too-large-to-copy";

/// Every ID a limitation has.
#[cfg(test)]
const IDS: [&str; 34] = [
    ISOLATION,
    TOOLCHAINS_NOT_PINNED,
    SUPPLIED_OUTPUT,
    MATERIALIZED,
    SKIPPED_ENTRIES,
    UNWRITABLE_PATHS,
    FILES_ACCESS,
    CHANGED_WHILE_RUNNING,
    UNPREPARED,
    LINK_FREE_OMITTED,
    LENT_NOT_CACHED,
    LENT_BESIDE,
    LENT_LINKS_FAILED,
    LENT_TRANSITIVE,
    LENT_UNHELD,
    LENT_EXECUTABLES,
    RETAINED_CLEARED,
    RETAINED_KEPT,
    GIT_OBJECTS,
    IN_PLACE,
    WORKSPACE,
    BUILD_OUTPUTS_READ,
    SCOPE_ALONE,
    OWN_FILES,
    EXTRACTOR_WARNED,
    INSTALLED_OWN,
    INSTALL_FAILED,
    EXTRACTOR_HELD,
    DEPENDENCIES_BORROWED,
    LOCKFILES_MATCH,
    SPARSE_WITHOUT_SCOPE,
    STALE_INDEX_LOCK,
    CLONE_FALLBACK,
    TOO_LARGE_TO_COPY,
];

/// The catalog, read once. It is embedded, and its tests format every message, so it always reads.
fn catalog() -> &'static Catalog {
    static PARSED: OnceLock<Catalog> = OnceLock::new();
    PARSED.get_or_init(|| message_catalog(CATALOG).expect("the CLI's catalog parses"))
}

/// `message`, one of the CLI's own, in English. Its tests format each with every argument it is given.
fn english(message: &Message) -> String {
    catalog().format(message).expect("the CLI's catalog formats its own messages")
}

/// One limitation of a saved extraction: its message in the CLI's catalog, and that message's English.
#[derive(Clone, Debug, PartialEq)]
pub struct Limitation {
    english: String,
    message: Message,
}

impl Limitation {
    fn said(message: Message) -> Limitation {
        Limitation {
            english: english(&message),
            message,
        }
    }

    /// Its English, as `provenance.limitations` records it.
    pub fn english(&self) -> &str {
        &self.english
    }

    /// Its entry, as `provenance.limitationEntries` records it: its English and its words.
    pub fn entry(&self) -> Value {
        json!({"message": self.english, "words": [message_json(&self.message)]})
    }
}

/// `limitations` as a saved extraction's provenance records them, in order: their English (`limitations`) and their
/// entries (`limitationEntries`).
pub(crate) fn recorded(limitations: &[Limitation]) -> (Value, Value) {
    (
        limitations.iter().map(Limitation::english).collect(),
        limitations.iter().map(Limitation::entry).collect(),
    )
}

/// `message` naming the first `at_most` of `items` as `name`, and how many more as `more`: a limitation names a few,
/// then counts the rest.
fn naming(message: Message, name: &str, items: &[String], at_most: usize) -> Message {
    let named: Vec<String> = items.iter().take(at_most).cloned().collect();
    message.arg(name, named).arg("more", items.len().saturating_sub(at_most))
}

/// What a run isolated its extractor with: a container, or nothing, as local execution isn't a sandbox.
pub(crate) fn isolation(contained: bool) -> Limitation {
    let isolation = if contained { "container" } else { "none" };
    Limitation::said(Message::new(ISOLATION).arg("isolation", isolation))
}

pub(crate) fn toolchains_not_pinned() -> Limitation {
    Limitation::said(Message::new(TOOLCHAINS_NOT_PINNED))
}

/// Extractor output supplied in `file`, by its name alone.
pub(crate) fn supplied_output(file: &str) -> Limitation {
    Limitation::said(Message::new(SUPPLIED_OUTPUT).arg("file", file))
}

/// How a `commit`, or else the working tree, was materialized.
pub(crate) fn materialized(commit: bool) -> Limitation {
    let revision = if commit { "commit" } else { "working-tree" };
    Limitation::said(Message::new(MATERIALIZED).arg("revision", revision))
}

/// The submodules and special `entries` a materialization skipped, the first `at_most` named.
pub(crate) fn skipped_entries(entries: &[String], at_most: usize) -> Limitation {
    let message = Message::new(SKIPPED_ENTRIES).arg("count", entries.len());
    Limitation::said(naming(message, "entries", entries, at_most))
}

/// The `paths` this platform can't write, each with why, the first `at_most` named.
pub(crate) fn unwritable_paths(paths: &[String], at_most: usize) -> Limitation {
    let message = Message::new(UNWRITABLE_PATHS).arg("count", paths.len());
    Limitation::said(naming(message, "paths", paths, at_most))
}

pub(crate) fn files_access() -> Limitation {
    Limitation::said(Message::new(FILES_ACCESS))
}

/// An input that changed while the extractor ran.
#[derive(Clone, Copy)]
pub(crate) enum Changed {
    WorkingTree,
    BuildOutputs,
}

pub(crate) fn changed_while_running(changed: Changed) -> Limitation {
    let changed = match changed {
        Changed::WorkingTree => "working-tree",
        Changed::BuildOutputs => "build-outputs",
    };
    Limitation::said(Message::new(CHANGED_WHILE_RUNNING).arg("changed", changed))
}

/// The prepare `steps` of the environment file `environment` that didn't run without `--trust`.
pub(crate) fn unprepared(steps: &[String], environment: &str) -> Limitation {
    Limitation::said(
        Message::new(UNPREPARED)
            .arg("count", steps.len())
            .arg("steps", steps.to_vec())
            .arg("environment", environment),
    )
}

/// The links and special files a link-free copy left out, the first `at_most` named.
pub(crate) fn link_free_omitted(paths: &[String], at_most: usize) -> Limitation {
    Limitation::said(naming(Message::new(LINK_FREE_OMITTED), "paths", paths, at_most))
}

pub(crate) fn lent_not_cached() -> Limitation {
    Limitation::said(Message::new(LENT_NOT_CACHED))
}

/// The working tree's packages lent beside the `node_modules` `directories` a commit tracks files in, and the entries it
/// tracks there that the working tree also installs (`shadowed`), the first `at_most` named.
pub(crate) fn lent_beside(directories: &[String], shadowed: &[String], at_most: usize) -> Limitation {
    let message = Message::new(LENT_BESIDE)
        .arg("directories", directories.to_vec())
        .arg("count", shadowed.len());
    Limitation::said(naming(message, "entries", shadowed, at_most))
}

/// The links that couldn't be made into the copy, each with why, the first `at_most` named.
pub(crate) fn lent_links_failed(links: &[String], at_most: usize) -> Limitation {
    Limitation::said(naming(Message::new(LENT_LINKS_FAILED), "links", links, at_most))
}

/// Workspace packages, by name, that installed packages import from the working tree.
pub(crate) fn lent_transitive(packages: Vec<String>) -> Limitation {
    Limitation::said(Message::new(LENT_TRANSITIVE).arg("packages", packages))
}

/// Installed packages, each `name → path`, that are the repository's own source the copy doesn't hold.
pub(crate) fn lent_unheld(packages: Vec<String>) -> Limitation {
    Limitation::said(Message::new(LENT_UNHELD).arg("packages", packages))
}

/// Workspace packages, by name, whose executables run the working tree's source.
pub(crate) fn lent_executables(packages: Vec<String>) -> Limitation {
    Limitation::said(Message::new(LENT_EXECUTABLES).arg("packages", packages))
}

/// The `node_modules` an earlier run left, removed from the `directories` the commit tracks files in.
pub(crate) fn retained_cleared(directories: Vec<String>) -> Limitation {
    Limitation::said(Message::new(RETAINED_CLEARED).arg("directories", directories))
}

/// A leased workspace's own installs kept from an earlier run, each `node_modules (lockfile)`.
pub(crate) fn retained_kept(installs: Vec<String>) -> Limitation {
    Limitation::said(Message::new(RETAINED_KEPT).arg("installs", installs))
}

pub(crate) fn git_objects() -> Limitation {
    Limitation::said(Message::new(GIT_OBJECTS))
}

/// Where an extraction in place ran.
#[derive(Clone, Copy)]
pub(crate) enum InPlace {
    /// The working tree.
    WorkingTree,
    /// A clean checkout of the commit.
    Clean,
    /// A checkout of the commit whose tracked files are unmodified (`--in-place`).
    Unmodified,
}

pub(crate) fn in_place(checkout: InPlace) -> Limitation {
    let checkout = match checkout {
        InPlace::WorkingTree => "working-tree",
        InPlace::Clean => "clean",
        InPlace::Unmodified => "unmodified",
    };
    Limitation::said(Message::new(IN_PLACE).arg("checkout", checkout))
}

/// An extraction in a workspace of `strategy` that Projections owns.
pub(crate) fn workspace(strategy: &str) -> Limitation {
    Limitation::said(Message::new(WORKSPACE).arg("strategy", strategy))
}

/// The `files` build outputs read from disk, matching `globs`.
pub(crate) fn build_outputs_read(files: usize, globs: Vec<String>) -> Limitation {
    Limitation::said(Message::new(BUILD_OUTPUTS_READ).arg("count", files).arg("globs", globs))
}

pub(crate) fn scope_alone() -> Limitation {
    Limitation::said(Message::new(SCOPE_ALONE))
}

pub(crate) fn own_files() -> Limitation {
    Limitation::said(Message::new(OWN_FILES))
}

/// A `warning` the extractor reported, as it said it.
pub(crate) fn extractor_warned(warning: String) -> Limitation {
    Limitation::said(Message::new(EXTRACTOR_WARNED).arg("warning", warning))
}

/// The commit's own Node packages installed with `commands`, as its `lockfiles` differ, the first `at_most` named.
pub(crate) fn installed_own(commands: Vec<String>, lockfiles: &[String], at_most: usize) -> Limitation {
    let message = Message::new(INSTALLED_OWN).arg("commands", commands);
    Limitation::said(naming(message, "lockfiles", lockfiles, at_most))
}

/// Installing the commit's own packages failed for `reason`, as its `lockfiles` differ, the first `at_most` named.
pub(crate) fn install_failed(lockfiles: &[String], at_most: usize, reason: &str) -> Limitation {
    let message = Message::new(INSTALL_FAILED).arg("reason", reason);
    Limitation::said(naming(message, "lockfiles", lockfiles, at_most))
}

/// The extractor held fixed over a commit whose `lockfiles` differ, the first `at_most` named.
pub(crate) fn extractor_held(lockfiles: &[String], at_most: usize) -> Limitation {
    Limitation::said(naming(Message::new(EXTRACTOR_HELD), "lockfiles", lockfiles, at_most))
}

/// Dependencies borrowed for a commit whose `lockfiles` differ, the first `at_most` named, and the `remedy` the catalog
/// says (`offline`, `not-remote`, `untrusted`, `held`, or any other for declaring prepare steps).
pub(crate) fn dependencies_borrowed(lockfiles: &[String], at_most: usize, remedy: &str) -> Limitation {
    let message = Message::new(DEPENDENCIES_BORROWED).arg("remedy", remedy);
    Limitation::said(naming(message, "lockfiles", lockfiles, at_most))
}

pub(crate) fn lockfiles_match() -> Limitation {
    Limitation::said(Message::new(LOCKFILES_MATCH))
}

pub(crate) fn sparse_without_scope() -> Limitation {
    Limitation::said(Message::new(SPARSE_WITHOUT_SCOPE))
}

pub(crate) fn stale_index_lock() -> Limitation {
    Limitation::said(Message::new(STALE_INDEX_LOCK))
}

/// A checkout that couldn't be cloned copy-on-write, with the `error`.
pub(crate) fn clone_fallback(error: String) -> Limitation {
    Limitation::said(Message::new(CLONE_FALLBACK).arg("error", error))
}

/// A mebibyte, in bytes: a copy limit that is a whole number of them is said in them.
const MEBIBYTE: usize = 1024 * 1024;

/// The limit a revision too large to copy whole exceeds.
pub(crate) enum Exceeded {
    /// This many files.
    Files(usize),
    /// This many bytes.
    Bytes(usize),
}

/// A revision too large to copy whole, so only the `paths` copied, the first `at_most` named.
pub(crate) fn too_large_to_copy(exceeded: Exceeded, paths: &[String], at_most: usize) -> Limitation {
    let message = Message::new(TOO_LARGE_TO_COPY);
    let message = match exceeded {
        Exceeded::Files(files) => message.arg("over", "files").arg("files", files),
        Exceeded::Bytes(bytes) if bytes.is_multiple_of(MEBIBYTE) => message.arg("over", "mebibytes").arg("mebibytes", bytes / MEBIBYTE),
        Exceeded::Bytes(bytes) => message.arg("over", "bytes").arg("bytes", bytes),
    };
    Limitation::said(naming(message, "paths", paths, at_most))
}
