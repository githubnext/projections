---
section: fixes
---

- **The database renderer declares that a column's type is code** (#PR). The `code-font` check read a nullable multi-word SQL type, such as `timestamp with time zone?`, as a question in words set in monospace, and failed the database view. A column's type is the type its schema declares, so the renderer now marks it as code in its row and in its `Type changed` and `Made required` lines, and the check takes it at its word. The new `sql-circulation` scenario, a PostgreSQL schema in two schemas, covers it.
