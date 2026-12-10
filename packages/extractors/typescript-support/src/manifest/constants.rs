//! The syntax the manifest rules read: Node's subpath keys and semver range operators. The names and tables that
//! describe the extractor's choices (conditions, extensions, tooling directories) are `rules.json`'s instead.

/// The prefix of a subpath key in an `exports` object; an object without one maps conditions for the root subpath.
pub(super) const SUBPATH_PREFIX: &str = ".";

/// The root subpath, which `types` or `typings` names when there is no `exports`.
pub(super) const ROOT_SUBPATH: &str = ".";

/// The prefix of a package-relative subpath or path (`./client`), which `typesVersions` keys leave out.
pub(super) const RELATIVE_PREFIX: &str = "./";

/// The comparison operators a `typesVersions` range's comparator may start with, longest first so `>=` isn't read as
/// `>`; a comparator without one is `=`.
pub(super) const OPERATORS: [&str; 5] = [">=", "<=", ">", "<", "="];
