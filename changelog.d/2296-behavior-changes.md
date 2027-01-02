---
section: behavior-changes
---

- **The Swift extractor SDK refuses a `\` in a declared path: use `/`** (#2296). Its new `Request.declaredPath(_:)` and `RepositoryPaths.declared(_:)`, `Request.subjectExists(_:)` and `Request.subjectMatches(_:)`, and the swift-api built-in's `packagePath` and `symbolGraphPath` inputs, refuse a path with a `\` on every system. An anchor's `..` may now leave the project, never the repository, and a glob anchor's `.` and `..` steps resolve by their text. A file the revision lists whose name holds a `\` is still read.
