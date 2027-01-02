---
section: behavior-changes
---

- **A scope glob's alternatives may nest 100 deep, counting empty groups** (#2282) (was 124, not counting them). Every group counts, `{}` and `{,}` included, in the runner's globs and in every extractor SDK's matching of `repository.declaredScope`, as globset 0.4.22 counts them when it parses a glob. A deeper glob names only the path it is, as before, and a definition can't declare one.
