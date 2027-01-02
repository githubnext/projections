---
section: behavior-changes
---

- **The Java extractor SDK holds declared paths to one rule: `/` only, within the repository** (#2283). `Request.subjectExists` and `Request.subjectMatches` now accept an anchor whose `..` leaves the project for a sibling, resolving `.` and `..` by their text, where they refused any `..`; one that climbs above the repository is still refused. They refuse an anchor or glob anchor that holds a `\` on every system, saying to use `/`, where Windows read it as a separator and other systems as part of a file's name. The new `Request.declaredPath` resolves a path an input names the same way. The Spring built-ins refuse a `\` in `inputs.project` on every system, and `jpa-schema` resolves a selection in `inputs.sources` the same way, so `lib/../src` selects what `src` does. A file the revision lists whose name holds a `\`, which Linux and macOS allow, is still read by that name.
