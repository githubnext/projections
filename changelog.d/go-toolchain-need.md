---
section: fixes
---

- **Explore reports a Go older than the module requires, and the failure says how to fix it** (#PR). When a module's `go.mod` (or its workspace's `go.work`) required a newer Go than the one installed, `projections explore` proposed `go-public-api` and `go-request-flows` with only a network need, and every extraction then failed, because the Go built-ins run Go with `GOTOOLCHAIN=local`. Explore now reads the `go` line, asks the installed `go` only for its version (with `GOTOOLCHAIN=local`, so nothing downloads), and reports an install need naming the version and both fixes: install that Go, or set `GOTOOLCHAIN=auto` and grant it. Offline, a `go` granted `GOTOOLCHAIN=auto` needs the same unless a module cache already holds that toolchain. The sweep leaves such a candidate out. An extraction that still fails this way reports the built-in's own advice instead of `go list failed`, and no longer blames `go.sum` or suggests prepare steps in `environment.json`.
