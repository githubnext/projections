---
section: built-ins
---

- **`go-orm-schema` draws a Go application's xorm and GORM models as a database schema** (#PR). It reads the models the code registers (xorm's `RegisterModel`, `Sync` and `Sync2`, GORM's `AutoMigrate`) and their struct tags from Go source, with no Go toolchain, build, database or `--trust`: tables named by `TableName()` or the ORM's naming (xorm's configured mapper, GORM's pluralized snake case), columns with their Go and SQL types, defaults and nullability, embedded structs and `gorm.Model`, primary keys, indexes and composite unique keys, and GORM's belongs-to, has-one, has-many and many-to-many associations. xorm declares no foreign keys, so a `<table>_id` column is linked to the table it names, marked inferred (`inferForeignKeys: false` turns that off). The `database` renderer draws it. `projections explore` proposes it for a repository whose Go code registers models. See [Go ORM schema](docs/builtins/extractors/go-orm-schema.md).
