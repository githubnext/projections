---
section: authoring
---

- **The Swift extractor SDK reads the runner's copy with no links in it** (#SWIFTLINKFREE). With `"linkFree": ["windows"]` in a Swift extractor's `extractor` (see `docs/runner/link-free.md`), `Request.readBytes(_:maxBytes:)` and `Request.readText(_:)` read the revision's files from `repository.linkFree.root` there, where the SDK otherwise refuses to read a revision on disk. A file the copy left out, a link or a special file, reads as absent.
