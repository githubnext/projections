---
section: behavior-changes
---

- **The Elixir extractor SDK refuses a `\` in a declared path: use `/`** (#2289). Its new `Request.declared_path/2`, `Request.subject_exists?/2` and `Request.subject_matches?/2`, the Elixir library's `Projections.Elixir.Paths.normalize/1`, and so the Ecto built-in's `paths` and `migrations` and the Phoenix built-in's `router` inputs, refuse a path with a `\` on every system, where Windows read it as a separator. An anchor's `..` may now leave the project, never the repository, and a glob anchor's `.` and `..` steps resolve by their text. A file the revision lists whose name holds a `\` is still read.
