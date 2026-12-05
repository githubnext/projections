---
section: behaviour-changes
---

- **`cargo-dependencies` package IDs always carry the semver-compatible line** (#440). A registry or Git package is now `cargo:<name>:<source>@<line>` (`@1`, `@0.4`) even when only one version resolves, so its ID no longer changes when another version of the crate comes or goes. A compatible update is still one modified package, and a new major line is a separate package. A comparison against an extraction made by an earlier release shows each such package as removed and added once.
