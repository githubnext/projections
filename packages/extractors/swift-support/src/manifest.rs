//! A Swift package manifest's package graph: its products, targets, target
//! dependencies and package dependencies. [`statics::read`] reads it from
//! `Package.swift` without running anything; [`dump::read`] from the JSON
//! `swift package dump-package` prints. Both give the same [`Manifest`].

pub mod dump;
mod requirement;
pub mod statics;

use projections_extractor_sdk::redaction::url_without_credentials;
use std::borrow::Cow;

pub use requirement::Requirement;

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Manifest {
    pub name: String,
    /// The `// swift-tools-version:` the manifest declares, when read statically.
    pub tools_version: Option<String>,
    pub products: Vec<Product>,
    pub dependencies: Vec<Dependency>,
    pub targets: Vec<Target>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Product {
    pub name: String,
    /// `library`, `executable`, `plugin` or `macro`.
    pub kind: String,
    /// A library's `automatic`, `static` or `dynamic` linkage.
    pub linkage: Option<String>,
    pub targets: Vec<String>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Dependency {
    /// SwiftPM's package identity: the last component of its URL or path
    /// without `.git`, or its registry ID, lowercased.
    pub identity: String,
    /// The identity SwiftPM itself gives it when that differs from `identity`, one it takes from its location's
    /// credentials (`https://token@host`): only to find the package a target's dependency names by it, never written
    /// out.
    pub alias: Option<String>,
    /// The name an old manifest gives it (`.package(name:url:…)`).
    pub name: Option<String>,
    pub source: Source,
    pub requirement: Requirement,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Source {
    /// A Git repository: a URL, or a local repository's path.
    Repository(String),
    /// A local directory, relative to the package's root.
    Local(String),
    /// A package registry ID, `scope.name`.
    Registry(String),
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Target {
    pub name: String,
    /// `regular`, `executable`, `test`, `system`, `binary`, `plugin` or `macro`.
    pub kind: String,
    /// The directory or artifact it declares, if any.
    pub path: Option<String>,
    pub dependencies: Vec<TargetDependency>,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct TargetDependency {
    pub kind: DependencyKind,
    pub name: String,
    pub condition: Condition,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum DependencyKind {
    /// A target, or a product named like its package.
    ByName,
    Target,
    /// A product of the package the manifest names, when it names one.
    Product {
        package: Option<String>,
    },
}

/// When a dependency applies: on these platforms (lowercased, as SwiftPM
/// writes them: `linux`, `macos`) and with these package traits enabled.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct Condition {
    pub platforms: Vec<String>,
    pub traits: Vec<String>,
}

impl Condition {
    pub fn is_empty(&self) -> bool {
        self.platforms.is_empty() && self.traits.is_empty()
    }
}

/// SwiftPM's identity for a package at `location`, a URL or a path.
pub fn identity(location: &str) -> String {
    // A URL with no path (`https://token@host`) would otherwise name the package by its credentials.
    as_written(&url_without_credentials(location))
}

/// The identity SwiftPM gives the package at `location` when it differs from [`identity`]'s: one it takes from the
/// location's credentials, a target may name the package by. `None` when they agree.
pub fn identity_alias(location: &str) -> Option<String> {
    let written = as_written(location);
    (written != identity(location)).then_some(written)
}

/// The last component of `location`, a URL or path, without `.git`, lowercased; for a URL with no path, its whole
/// authority (`host:8443`), so packages on different hosts never share an identity by their port. A URL's query and
/// fragment (`?…`, `#main`) are no part of it.
fn as_written(location: &str) -> String {
    let (location, authority) = match location.split_once("://") {
        Some((scheme, rest)) => {
            let rest = rest.split(['?', '#']).next().unwrap_or(rest);
            (&location[..scheme.len() + "://".len() + rest.len()], Some(rest))
        }
        None => (location, None),
    };
    let trimmed = location.trim_end_matches('/');
    let last = match authority.map(|authority| authority.trim_end_matches('/')) {
        Some(authority) if !authority.contains(['/', '\\']) => authority,
        _ => trimmed.rsplit(['/', '\\', ':']).next().unwrap_or(trimmed),
    };
    last.strip_suffix(".git").unwrap_or(last).to_lowercase()
}

/// The identity of the package at `location` that SwiftPM `supplied` (in `dump-package` output or a version 2 or 3
/// `Package.resolved`), unless `location` has credentials: then [`identity`]'s, from the location without them, since
/// SwiftPM can name a URL with no path (`https://token@host`) by its credentials. For a location with a path, that is
/// SwiftPM's own identity.
pub fn supplied_identity(supplied: &str, location: &str) -> String {
    match url_without_credentials(location) {
        Cow::Borrowed(_) => supplied.to_owned(),
        Cow::Owned(_) => identity(location),
    }
}

/// Why a manifest can't be read without running it.
#[derive(Debug)]
pub struct Unsupported {
    pub line: Option<usize>,
    pub message: String,
}

impl std::fmt::Display for Unsupported {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self.line {
            Some(line) => write!(f, "line {line}: {}", self.message),
            None => f.write_str(&self.message),
        }
    }
}

impl std::error::Error for Unsupported {}
