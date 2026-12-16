---
section: behaviour-changes
---

- **A Go SDK `Pass` written without field names no longer compiles** (#1229). `Pass` in the Go SDK's `publicapi` and `requestflows` packages now has an unexported field, which marks the pass that reports a composition's missing pass. Write `publicapi.Pass{Name: "mine", Run: run}` rather than `publicapi.Pass{"mine", run}`, and the same for `requestflows.Pass`.
- **An `openapi` projection with invalid `inputs.extensions` fails even when its document is missing** (#1229). `openapi` now builds and checks its composition before it looks for the document, so an `inputs.extensions` it can't read fails the extraction instead of the projection extracting as absent. Fix the input, or remove it.
