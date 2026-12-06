---
section: authoring
---

- **`explore` proposes published Go modules below a root module** (#PR). In a repository whose root `go.mod` is a server or CLI, the API people import often lives in a nested module such as `api/` or `sdk/`, which `explore` didn't propose. Beside the root module, it now proposes each nested module the root `go.mod` requires or replaces, or that has its own version tags (`api/v1.2.0`), and lists them before the root when the root module is a program (a `main` package at the root, or only `cmd/` commands and `internal/` packages). Nested modules that nothing requires and that have no tags, such as tools modules, are still left out. See [Go public API](docs/builtins/extractors/go-public-api.md#what-it-reads).
