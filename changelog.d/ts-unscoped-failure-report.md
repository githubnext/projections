---
section: fixes
---

- **`typescript-public-api` reports its failure when it has only a tsconfig** (#PR). Without entry points, a program whose errors kept the public API from being found failed with no failure report, so the reason fell back to a line of stderr. It now reports "TypeScript reported N errors in the sources the public API reads" with its first error, as it does with entry points.
