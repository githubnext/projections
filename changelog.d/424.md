---
section: fixes
---

- **`rust-public-api` expands glob re-exports of other crates** (#PR). A facade crate whose `lib.rs` is `pub use inner::*` (as libraries split into a facade and a builder crate do) extracted only its crate entity, because rustdoc JSON keeps the glob as a single `use` of another crate. The extractor now finds that crate with `cargo metadata`, documents it with `cargo rustdoc` too (workspace members with the features Cargo resolves for them, registry crates as Cargo unifies them, at most eight crates) and emits its items at the paths users import them from, such as `rust:facade::Command`. An item that is both glob- and explicitly re-exported appears once, and the module's own names hide the glob's. A crate it can't document, or any in an imported `rustdocJson`, leaves a `rust:<module>::*` re-export and an entry in `metadata.limitations` instead of nothing.
