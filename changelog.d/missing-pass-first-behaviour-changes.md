---
section: behaviour-changes
---

- **A Go SDK `Pass` written without field names no longer compiles, and `Extract` runs `compose` for every revision** (#1229). `Pass` in the Go SDK's `publicapi` and `requestflows` packages now has an unexported field, which marks the pass that reports a composition's missing pass. Write `publicapi.Pass{Name: "mine", Run: run}` rather than `publicapi.Pass{"mine", run}`, and the same for `requestflows.Pass`. In addition, `Extract` in both packages now calls `compose` and checks the composition before it looks for the Go module, including for a revision that has none. A composition that names a pass it doesn't have therefore fails the extraction for such a revision, where it previously returned an absent extraction.
- **An `openapi` projection with invalid `inputs.extensions` fails even when its document is missing** (#1229). `openapi` now builds and checks its composition before it looks for the document, so an `inputs.extensions` it can't read fails the extraction instead of the projection extracting as absent. Fix the input, or remove it.
