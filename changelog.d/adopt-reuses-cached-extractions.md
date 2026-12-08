---
section: fixes
---

- **`adopt` right after `explore --sweep` no longer extracts an environmental projection again** (#PR). `explore --sweep` and `adopt` ran without the persistent extraction cache that other commands share, so a projection whose extractor depends on the toolchain (such as `go-public-api`, `typescript-public-api`, `rust-public-api` or `cargo-dependencies`), whose kept sweep results `adopt` can't reuse, ran its extractor on every change again: `adopt --dry-run` and then `adopt` each repeated a sweep that had taken many minutes. Both now read and write the extraction cache, which keys an environmental extraction by its environment too, so `adopt` extracts only what changed since the sweep and says so in its note. Observed projections, whose extractions are never reused, are still swept again, and `adopt` now says why.
