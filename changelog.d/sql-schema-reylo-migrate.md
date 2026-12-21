---
section: fixes
---

- **`sql-schema` reads Reylo Migrate projects** (#1525). A Reylo Migrate project's migrations matched no layout, so they ran as numbered files with `init.sql` last, and a migration that changed a table `init.sql` creates wasn't read: a comparison could show no change for a pull request that changed the schema. It now reads the `schema.sql` beside a project's `reylo.lock`, and without one replays the migrations in the order the lock lists them (`layout: reylo`). Its history tables, `__reylo_migrations` and `__reylo_migrations_lock`, are left out as other tools' are. Thanks to @colinhacks for the fix.
- **A migration directory of numbered and unnumbered files warns that the unnumbered ones run last** (#1525). When no tool's layout matches, the files run in numbered order with the unnumbered ones after; the warning names the first one, since its tool may run it first. Thanks to @colinhacks for adding it.
