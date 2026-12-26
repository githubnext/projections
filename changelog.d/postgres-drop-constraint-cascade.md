---
section: fixes
---

- **SQL schema extraction replays PostgreSQL foreign key drops from `DROP CONSTRAINT CASCADE`** (#1484). It removes foreign keys that depend on the dropped primary or unique key and reports ambiguous dependencies when multiple keys could support the same reference.
