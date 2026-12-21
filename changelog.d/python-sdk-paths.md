---
section: authoring
---

- **The Python extractor SDK reads the revision's files safely** (#PR). `Request.read_text()` and `Request.read_bytes()` read a file of the examined revision by its path in the project, only when it is one of the revision's own files (within the declared scope, and not one Git ignores), never through a symlink, even one swapped in after the path was checked, and at most `MAX_READ_BYTES` unless told otherwise. `Request.resolve_path()` and `Request.repository_path()` give a path on disk and from the repository's root; a path may leave the project with `..`, but never the repository. A refused path raises `ExtractorInputError`, saying why. With `Request.run()`, the SDK now passes the conformance suite's paths-and-processes tier, as the Rust and C# SDKs do. See [the SDK's README](packages/cli/python/README.md#read-the-revisions-files).
