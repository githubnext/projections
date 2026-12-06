---
section: renderer-authors
---

- **`BreakableText` takes the text that follows it** (#470). When a value is drawn as several runs (a signature with changed parts marked), pass each run the text of the run after it in `next`: `BreakableText` then breaks after the run only where the whole value may break, so a run ending `fn(a_` before a `)` run no longer breaks before the bracket, and a name run before a `(` run breaks before the bracket. Without `next`, a run still breaks after a trailing space or separator.
