---
section: fixes
---

- **A Rust extractor reads a copied revision's files from the runner's listing** (#1456). In a materialized workspace with `repository.files`, the Rust SDK checked a subject, an input and a file's existence on disk, so a file a prepare step left behind counted as part of the revision. It now reads the listing, as in place and in a workspace, and as the other SDKs do; declare generated files in `execution.buildOutputs`.
