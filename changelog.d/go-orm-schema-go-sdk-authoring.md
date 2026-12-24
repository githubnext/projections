---
section: authoring
---

- **Add your team's conventions to `go-orm-schema` in Go** (#PR). It's built from the Go SDK's public `goorm` package (`github.com/githubnext/projections/packages/extractors/sdk-go/goorm`): `Read` reads a Go file's structs, tags, `TableName()` methods and model registrations, `ResolveModels` resolves the registered xorm and GORM models into tables, and `goorm.Default` is the built-in's named stages (`files`, `models`, `conventions`, `entities`). A convention is a stage of your own, composed on top in a small Go program. See [Extending](packages/extractors/sdk-go/goorm/README.md#extending).
- **The Go SDK builds `database/v0` extractions** (#PR). Its new `extractor/database` package is the Rust SDK's `database` module for Go: an `Emitter` adds tables, columns, keys, indexes and foreign keys and joins them as the built-in schema extractors do. See the [Go SDK](packages/extractors/sdk-go/README.md).
