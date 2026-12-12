---
section: behaviour-changes
---

- **`typescript-public-api` reads a wildcard export's matches as Node resolves them** (#951). For a package whose `exports` excludes subpaths with `null` under a broader pattern, the excluded declarations drop out of the extraction, so a comparison against an extraction from an earlier version shows them as removed. A match that an exact key or a more specific pattern also names is now read only through that key. The same rule applies to patterns in `inputs.entrypoints`.
