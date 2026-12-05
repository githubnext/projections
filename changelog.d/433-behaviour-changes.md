---
section: behaviour-changes
---

- **`typescript-public-api` wildcard subpaths report fewer exports** (#433). For a package with a wildcard export (`"./*"`), a declaration re-exported by several modules is now reported under one subpath, and tests and tooling directories under the pattern are left out. Comparing a base extracted before the upgrade with a head extracted after it shows those exports as removed once; re-extract the base to compare like with like.
