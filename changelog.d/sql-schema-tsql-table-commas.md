---
section: fixes
---

- **`sql-schema` reads SQL Server tables whose column list has a comma too many or one missing** (#PR). SQL Server accepts a comma before a `CREATE TABLE` list's closing parenthesis, and a table constraint (`CONSTRAINT [PK_T] PRIMARY KEY CLUSTERED ([Id])`) right after the last column without a comma, and SSDT projects deploy both. In the `sqlserver` dialect, such a table was listed in `metadata.skipped` and missing from the schema; it's now read. The other dialects still don't read them, as their databases reject them. Refs F-7b1374846daf.
