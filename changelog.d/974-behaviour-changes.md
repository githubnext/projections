---
section: behaviour-changes
---

- **Go extractions download modules into Projections' module cache, not yours** (#974). Unless you set `GOMODCACHE` and the definition grants it (which `projections explore` and `adopt` do), `go-public-api`, `go-request-flows` and other extractors that run `go` use `toolchains/go-modules` in Projections' per-user cache. A module already in your own module cache is copied from it, even offline; any other is fetched as before, and a module `GOPRIVATE` or `GONOPROXY` names is fetched directly, as Go does, even when your own cache holds it. To keep using your own module cache, set `GOMODCACHE` and grant it through `execution.environment`. See [toolchain caches](docs/runner/caches.md#toolchain-caches).
