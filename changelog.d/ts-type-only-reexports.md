---
section: fixes
---

- **`typescript-public-api` preserves type-only re-exports so switching a class to `export type` or `export type *` drops its constructor and static members** (#1460, fixes #1451). Re-exporting a class through `export type { Widget }`, `export { type Widget }`, `export type *`, `import type`, or a chain through one previously resolved to the underlying class declaration and still reported its constructor and static members as public API. Type-only class re-exports are now emitted as `type` entities (`type class Widget`, `contract.term: "type-only class"`) without runtime constructor or static members while keeping their instance members and nominal brand, so `api-compatibility` classifies removing runtime construction and static access as breaking. Thanks to @joefeser for finding, reporting and fixing it.
