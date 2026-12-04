---
section: renderer-authors
---

- **Comparison `init` carries the engine's review** (#338). `init.review` (`{status, reviewable, content, identity, variation}`) reports whether the comparison changed and how many changes are reviewable. Format change counts with `reviewSentence(init.review)` from `@githubnext/projections-sdk/renderer` instead of counting `comparison.changes`, which also lists changes that only varied within tolerance. Older hosts omit it, so show no count when absent. `isComparisonReview` validates the shape; an `init` with a malformed review is rejected.
