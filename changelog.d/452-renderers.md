---
section: renderers
---

- **The `dependencies` graph folds a root's indirect requirements into its summary** (#452). A relationship from a project marked `data.indirect`, as `go-dependencies` marks Go's `// indirect` requirements, no longer makes its package a direct dependency: unless it changes, it collapses into the project's "N more packages" card, and it isn't counted among the changed direct dependencies.
