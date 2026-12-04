---
section: renderer-authors
---

- **A comparison's `init` carries the engine's review** (#PR). `init.review` (`{status, reviewable, content, identity, variation}`) says whether the comparison changed and how many changes are reviewable. To show a count of changes, word it with `reviewSentence(init.review)` from `@githubnext/projections/renderer` rather than counting `comparison.changes`, which also lists changes that only varied within tolerance. Hosts that predate it send none, so show no count then. `isComparisonReview` checks one; a host's `init` with a malformed review is refused.
