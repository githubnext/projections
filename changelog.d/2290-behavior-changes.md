---
section: behavior-changes
---

- **The Go extractor SDK refuses a `\` in a declared path, and lets an anchor leave the project** (#2290). `Request.SubjectExists` and `Request.SubjectMatches` refuse an anchor with a `\` on every system, saying to use `/`, and resolve its `.` and `..` steps by their text, so `../shared/b.txt` and `src/../*.txt` work where they were refused; one that climbs above the repository is still refused. New `Request.DeclaredPath` resolves a path an input declares the same way, as the Rust SDK's `Context::declared_path` does. A file the revision lists whose name holds a `\` is still read by that name on Linux and macOS.
