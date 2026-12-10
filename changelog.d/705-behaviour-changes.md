---
section: behaviour-changes
---

- **A sweep reports a candidate whose every extraction failed as `blocked`** (#705): a new `status` in `explore --sweep --json` and `--json-lines` rows, with its first error as `error` and no `signal`, where it was `ready` and `quiet` (or `failed`), counting the changes outside its relevance hints. `adopt` skips it. Explore couldn't predict what such candidates need (a repository's own code generation, a package it never installed); the sweep's own extractions show it.
