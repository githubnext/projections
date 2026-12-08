//! The names the manifest rules recognize. Each mirrors a constant of the Node helper's, named beside it.

/// Conditions that choose a module format or its types rather than an environment: they never label an entry
/// (`format` in `conditions.ts`). A `types@<range>` condition is one too ([`TYPES_VERSIONED_PREFIX`]).
pub(super) const FORMAT_CONDITIONS: [&str; 6] = ["import", "require", "module", "module-sync", "default", "types"];

/// The prefix of a `types` condition for a range of compiler versions (`types@>=5.0`), a format condition.
pub(super) const TYPES_VERSIONED_PREFIX: &str = "types@";

/// Conditions TypeScript always matches (`always` in `conditions.ts`).
pub(super) const ALWAYS_CONDITIONS: [&str; 2] = ["types", "default"];

/// The condition TypeScript prefers among the format conditions when it always resolves.
pub(super) const TYPES_CONDITION: &str = "types";

/// The prefix of a subpath key in an `exports` object; an object without one maps conditions for the root subpath.
pub(super) const SUBPATH_PREFIX: &str = ".";

/// The root subpath, which `types` or `typings` names when there is no `exports`.
pub(super) const ROOT_SUBPATH: &str = ".";

/// Script and declaration extensions an export target that is code ends with: `.` then an optional `c` or `m`, `j`
/// or `t`, `s`, and an optional `x` (`/\.[cm]?[jt]sx?$/` in `outputs.ts`).
pub(super) const CODE_EXTENSIONS: [&str; 12] = [
    ".js", ".jsx", ".ts", ".tsx", ".cjs", ".cjsx", ".mjs", ".mjsx", ".cts", ".ctsx", ".mts", ".mtsx",
];

/// Directories of tests and tooling, whose files a pattern export doesn't expose as API (`TOOLING` in `patterns.ts`).
pub const TOOLING: [&str; 11] = [
    "test",
    "tests",
    "__tests__",
    "spec",
    "specs",
    "e2e",
    "scripts",
    "script",
    "examples",
    "fixtures",
    "bench",
];

/// The infixes that mark a file a test, whatever directory it is in (`/\.(?:test|spec)\./` in `patterns.ts`).
pub(super) const TEST_INFIXES: [&str; 2] = [".test.", ".spec."];

/// Declaration file extensions: a pattern of sources (`*.ts`) doesn't expose them (`/\.d\.[cm]?ts$/` in
/// `patterns.ts`).
pub(super) const DECLARATION_EXTENSIONS: [&str; 3] = [".d.ts", ".d.mts", ".d.cts"];

/// The file `typesVersions` maps the root subpath from when the manifest names no `types` (or `typings`) file.
pub(super) const DEFAULT_TYPES: &str = "index.d.ts";

/// The prefix of a package-relative subpath or path (`./client`), which `typesVersions` keys leave out.
pub(super) const RELATIVE_PREFIX: &str = "./";

/// The comparison operators a `typesVersions` range's comparator may start with, longest first so `>=` isn't read as
/// `>`; a comparator without one is `=`.
pub(super) const OPERATORS: [&str; 5] = [">=", "<=", ">", "<", "="];
