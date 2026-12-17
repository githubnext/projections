---
section: built-ins
---

- **`go-orm-schema` applies a table naming convention** (#go-orm-conventions). `inputs.conventions.naming.tables` names the tables xorm or GORM derives, as GORM's `NamingStrategy{TablePrefix}` does: a `prefix`, `suffix` and `case`, or a CEL hook, `name`, over the Go type's name and the ORM's. A table a `TableName()` names keeps its name, and foreign keys follow the renamed tables. No code and no `--trust`; without conventions, extractions are unchanged. See [Conventions](packages/extractors/go-orm-schema/README.md#conventions).
