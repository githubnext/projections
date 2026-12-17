---
section: authoring
---

- **Custom extractors get a cache of their own, and Cargo builds into one Projections keeps** (#PR). A custom extractor now gets a directory for its projection that lasts across runs and the revisions of a sweep, in `PROJECTIONS_EXTRACTOR_CACHE` and the request's `cache.directory` (`cacheDirectory` in the TypeScript SDK, `cache_directory` in Python and Rust, `CacheDirectory` in Go), so an extractor that compiles a harness against the examined revision's own crates builds it and its dependencies once rather than for every revision. It holds build output and downloads, never extractions, and nothing in it is part of an extraction's identity. Every extractor also gets a Cargo target directory in `CARGO_TARGET_DIR`. `projections doctor` and `projections cache prune` report and trim both, to 4 GiB (`PROJECTIONS_EXTRACTOR_CACHE_BYTES`) and 8 GiB (`PROJECTIONS_CARGO_TARGET_BYTES`) by default; see [extractor caches](docs/runner/caches.md#extractor-caches).
