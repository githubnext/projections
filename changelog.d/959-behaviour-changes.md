---
section: behaviour-changes
---

- **`go-orm-schema` reads fewer registrations and flattens fewer structs** (#959). When any file it reads calls `RegisterModel`, only those registrations are xorm models: a table that only a direct xorm `Sync` or `Sync2` creates (a migration's version table, say) no longer appears. GORM's `AutoMigrate` still declares its models. An untagged embedded struct in an xorm model is now one column named after its type, as xorm stores it; tag it `extends` to keep its fields as the table's columns. See [Go ORM schema](docs/builtins/extractors/go-orm-schema.md#what-it-reads).
