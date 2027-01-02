---
section: behavior-changes
---

- **The .NET extractor SDK holds declared paths to one rule: `/` only, within the repository** (#2269). `Request.SubjectExists` and `Request.SubjectMatches` now accept an anchor whose `..` leaves the project for a sibling, resolving `.` and `..` by their text, where they refused any `..`; one that climbs above the repository is still refused. They refuse an anchor or glob anchor that holds a `\` on every system, saying to use `/`, where Windows read it as a separator and other systems as part of a file's name. The new `Request.DeclaredPath` resolves a path an input names the same way. The .NET built-ins refuse a `\` in `inputs.project`, `inputs.assembly` and `inputs.snapshot` on every system. A file the revision lists whose name holds a `\`, which Linux and macOS allow, is still read by that name.
