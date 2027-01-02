---
section: behavior-changes
---

- **The Python extractor SDK refuses a `\` in a declared path, and lets an anchor leave the project** (#2284). `request.subject_exists()` and `request.subject_matches()` refuse an anchor with a `\` on every system, saying to use `/`, and resolve its `.` and `..` steps by their text, so `../shared/b.txt` and `src/../*.txt` work where they were refused; one that climbs above the repository is still refused. New `request.declared_path()` resolves a path an input declares the same way, as the Rust SDK's `Context::declared_path` does. The new `projections.declared()` refuses a `\` in any declared path, and the Django migrations library's `inputs.apps` and `inputs.exclude` globs refuse one through it. A file the revision lists whose name holds a `\` is still read by that name on Linux and macOS.
