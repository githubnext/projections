---
section: fixes
---

- **Xcode module graphs keep their targets when a local package is outside the repository.** The extractor skips that package and records the limitation. The other targets and dependencies remain in the graph.
