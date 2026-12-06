---
section: authoring
---

- **The Rust extractor SDK records a subject anchor checked by the extractor's own rules** (#450). `Context::subject_found(anchor, exists)` records an anchor the extractor matched itself (with Node's subpath patterns, say, rather than `subject_matches`'s globs): as a missing input when it doesn't exist, and toward the extraction's `presence`, as `subject_exists` and `subject_matches` do.
