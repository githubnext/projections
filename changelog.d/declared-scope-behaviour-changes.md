---
section: behaviour-changes
---

- **A custom extractor that validates its request against the published extractor-request schema must accept `repository.declaredScope`** (#1403). The schema's `repository` object allows no other properties, and the runner now sends `declaredScope` whenever the definition's scope has a glob, so such a check fails until it validates against this release's schema.
