//! How `typescript-public-api` reads a package's public API from its `package.json`: the rules the Node helper
//! applies (`src/typescript/{entries,conditions,versions,patterns,outputs}.ts`), stated in Rust for callers that
//! propose definitions without running the helper, such as `projections explore`.
//!
//! These are the extractor's own rules, not a description of them: a caller that needs one calls it here rather than
//! restating it. Both statements run the shared cases in `conformance/manifest.json` (`cargo test` here and
//! `node --test` for the helper), so changing a rule on one side without the other fails a test.
//!
//! - [`exports`]: the public subpaths `exports` (else `types` or `typings`) declares, and the code targets each set of
//!   environment conditions reaches, in the order TypeScript resolves them.
//! - [`labels`]: which of a subpath's condition branches are entries of their own, and their labels.
//! - [`types_versions`]: what `typesVersions` maps a subpath to for a compiler version.
//! - [`patterns`]: the files a pattern export (`./*` to `./src/*.ts`) exposes.

mod constants;
mod exports;
pub mod patterns;
pub mod types_versions;

pub use constants::TOOLING;
pub use exports::{Branch, Ordered, Subpath, code_target, exports, label, labels};

#[cfg(test)]
mod conformance;
