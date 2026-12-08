---
section: behaviour-changes
---

- **`explore` proposes `go-public-api` for an application's client packages alone** (#678). An application module, one whose own package is `main`, is now proposed for only its client packages, named in `inputs.patterns` (`./api`), rather than for every package in the module. Most of an application's importable packages are its own machinery, which changes on most pull requests and draws a large picture nobody imports. A client package is one whose directory is named `api`, `client` or `sdk`, one whose package doc comment calls it a client, or one another module of the repository imports. An application with no client package isn't proposed; set `patterns` to `["./..."]` to read the whole module. `go-public-api`'s default relevance hints now follow `patterns`, so a sweep samples the changes to those packages.
