---
section: fixes
---

- **`go-public-api` reports an empty API for a module without importable packages** (#392). A module containing only `package main` or `internal` packages, such as a service, failed with "Exported extraction must have protocolVersion 0, schema api/v0, entities and relationships", because the Go helper reported `null` instead of empty lists. Such a module now has an API with no declarations.
