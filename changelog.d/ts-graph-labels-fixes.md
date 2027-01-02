---
section: fixes
---

- **The TypeScript extractor SDK's `Graph` keeps `labelFormat` and `labelParts`** (#TBD). `Graph.entity`, `Graph.draw`, `Graph.connect` and `Context.entry` dropped an item's `labelFormat` and `labelParts`, so an extractor built on the SDK's pipeline lost whether its labels were code or text, and renderers set every label in the default format. Entities and relationships now keep both, and the `Node` and `Edge` types declare them.
