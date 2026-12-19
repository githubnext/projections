---
section: authoring
---

- **The extractor request has a new field, `repository.declaredScope`** (#1381). It holds the definition's scope as declared (its `execution.scope`, or what a built-in's inputs imply), repository-relative, with its globs as written, while `repository.scope` still names only the paths those globs match at the examined revision. The runner sends it only when the scope has a glob. `protocolVersion` stays `0`: extractors built with an earlier SDK ignore the field and behave as before. A custom extractor that validates its stdin against the published extractor-request schema, whose `repository` object allows no other properties, must allow `declaredScope` too, for example by validating against this release's schema.
