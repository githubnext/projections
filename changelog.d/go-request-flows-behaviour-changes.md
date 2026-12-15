---
section: behaviour-changes
---

- **`go-request-flows` now compares function bodies** (#1083). Editing a drawn function, handler or middleware can mark it modified even when its calls and line count stay the same. Comparing against an older extraction marks every such function modified because it lacks `data.implementationDigest`. Refresh the baseline with the new extractor to avoid that one-time difference.
