---
section: renderers
---

- **The database renderer groups tables by namespace** (#1529). When a schema's tables are in two or more namespaces (their schemas, from `data.namespace`, such as PostgreSQL's `billing`), each namespace's tables are drawn together in a dotted box headed with its name, after the tables in the default schema. Each namespace is laid out by its own keys, so a large schema with several namespaces is a few compact diagrams rather than one wide one, and often lays out in columns where it used to stack. A key between two namespaces runs between their boxes; one between two tables in the same column loops out to their right. A schema with one namespace or none draws as before. `sql-schema`, `rails-schema`, `ecto-schema`, `efcore-schema`, `drizzle-schema`, `jpa-schema` and `prisma-schema` write `data.namespace`. Thanks to @axiomofjoy for the request (#1529).
