---
section: fixes
---

- **`workspace-dependencies` accepts pnpm workspace members that share a name** (#PR). pnpm keeps every member when two share a name, as test fixtures that are never published often do, but the extraction failed on them. Each such member is now identified by its directory (`workspace:./fixtures/a`), labelled with its name, and listed in `metadata.limitations`; a dependency on the name points at the member the lockfile links. npm, Yarn and Bun refuse such a workspace, so with them it is still an error naming both manifests.
