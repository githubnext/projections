---
section: fixes
---

- **`workspace-dependencies` reads Bun workspaces** (#PR). It failed every revision of a Bun repository with "Unsupported package manager bun". It now detects Bun from `bun.lock`, `bun.lockb` or `packageManager: "bun@…"`, selects workspaces from `package.json` `workspaces` and resolves versions from `bun.lock`, Bun's text lockfile (Bun 1.2 and newer), the way Bun installs them. With only the binary `bun.lockb`, the graph shows declared ranges without resolved versions, and `metadata.limitations` says to run `bun install --save-text-lockfile` once.
- **Explore proposes `rust-public-api` per crate in a virtual workspace** (#PR). A root `Cargo.toml` with `[workspace]` and no `[package]` got one proposal that failed every change with "is a virtual manifest". Explore now proposes one projection per library crate with `inputs.package` set, for up to eight crates, starting with those the most other crates depend on. A root package still gets a single proposal.
- **A failing extractor tool is no longer reported as missing** (#PR). Every tool failure added "install the selected ecosystem's required tool explicitly", even when the tool was installed and ran, such as `cargo` reporting a virtual manifest. That advice now appears only when the tool can't be started.
