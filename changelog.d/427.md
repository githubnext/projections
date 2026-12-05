---
section: fixes
---

- **`rust-public-api` evidence names a workspace member's files correctly** (#PR). With `manifestPath` set to a member's manifest, such as `facade/Cargo.toml`, evidence doubled the member's directory (`facade/facade/src/lib.rs`), because rustdoc's span paths are relative to the workspace root, not the member. The extractor now reads the workspace root with `cargo metadata --no-deps` and resolves spans against it. Evidence for a standalone package or a root manifest is unchanged.
