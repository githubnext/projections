---
section: fixes
---

- **Generated rule messages name items by their labels, and a `never` rule's own `message` can reword its path**. `never`, `only`, `no-cycles` and `values` messages named entities by ID (`workspace:./packages/ui`); they now use the label people know (`@acme/ui`), and the ID only where two entities share a label. A `never` rule's `message` reads `path`, the entities from `from` to `to` in order, so a transitive rule can name the hops in its own words (see [the structural rules contract](docs/contracts/structural-rules.md#rules)). Keys and exceptions still use IDs.
