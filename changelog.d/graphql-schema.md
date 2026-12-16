---
section: built-ins
---

- **`graphql-schema` lists a GraphQL schema's types, fields and arguments, and marks the changes that break clients** (requested in #1233). It reads the schema committed SDL files define as one schema, `extend type` and the rest folded in, and skips files of operations and fragments. Each type, field, input field, enum value and directive is a row of the `api` renderer, a field's arguments in its signature as SDL writes them, and applied directives such as `@deprecated` are attributes. The `api-compatibility` comparator gains GraphQL rules, graphql-js's `findBreakingChanges` and `findDangerousChanges` reproduced, so a removed field, a new required argument or a field that became nullable shows as breaking. It runs nothing and needs no `--trust`; `projections explore` proposes it where a repository has schema files. Add your own conventions with the public `projections-extractor-graphql` crate.
