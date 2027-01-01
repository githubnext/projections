---
section: behaviour-changes
---

- **The `projections-extractor-prisma` Rust crate is removed** (#2091). `prisma-schema` now runs `@githubnext/projections-prisma` (#2080), so the Rust library its parser and stages lived in is gone. A Rust custom extractor that depends on `projections-extractor-prisma` no longer builds against this release: move it to a small TypeScript extractor on `@githubnext/projections-prisma`, whose default build has the same items and IDs ([Extending](packages/extractors/prisma-schema/README.md#extending)).
