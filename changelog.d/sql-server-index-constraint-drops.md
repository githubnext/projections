---
section: fixes
---

- **SQL schema extraction drops SQL Server constraints and indexes independently** (#1467). Dropping a default constraint preserves a same-name standalone index, including a unique index, and dropping that index preserves the default. Dropping a primary or unique key's backing index reports a diagnostic and keeps the constraint. Re-extract both sides of affected comparisons to avoid attributing these extraction changes to a schema change.
