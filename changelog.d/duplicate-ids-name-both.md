---
section: fixes
---

- **Two items with one ID fail naming both, so you can find the two declarations**. An extraction whose items share an ID already failed with `duplicate-id`, but the message named only the ID, and the Engine's only the second item's position (`IDs must be globally unique`). The Engine and every extractor SDK (TypeScript, Python, Go, .NET) now say `Two items have the id "M:Cases.Array([])": "Array" (Cases.cs:4) and "Array" (Cases.cs:5); entities and relationships share one set of IDs`: each item by its label (a relationship without one, by its endpoints) and where its first evidence is. This is the first step of [public API fidelity](docs/design/public-api-fidelity.md): an ID collision is never a silent merge.
