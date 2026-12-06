---
section: authoring
---

- **`explore` proposes Rust crates with the configuration docs.rs uses** (#PR). When a crate's `Cargo.toml` has `[package.metadata.docs.rs]`, its `rust-public-api` proposal follows the table's `features`, `all-features` and `no-default-features`, and the `--cfg` flags of its `rustc-args` and `rustdoc-args` (such as `--cfg tokio_unstable`), so the projection shows the API docs.rs readers see. It follows the table exactly and never enables every feature on its own; crates without the table are proposed with their default features as before. `rust-public-api` has new `rustflags` and `rustdocflags` inputs for those flags, passed as `CARGO_ENCODED_RUSTFLAGS` and `CARGO_ENCODED_RUSTDOCFLAGS`. See [Rust public API](docs/builtins/extractors/rust-public-api.md).
