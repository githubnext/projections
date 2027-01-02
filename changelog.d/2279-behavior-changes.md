---
section: behavior-changes
---

- **The Ruby extractor SDK refuses a `\` in a declared path: use `/`** (#2279). Its new `Request#declared_path`, `Request#subject_exists?` and `Request#subject_matches?`, and the Rails built-ins' `schema`, `schemas`, `snapshot`, `routes` and `inflections` inputs, refuse a path with a `\` on every system. An anchor's `..` may now leave the project, never the repository, and a glob anchor's `.` and `..` steps resolve by their text. A file the revision lists whose name holds a `\` is still read.
