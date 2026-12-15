---
section: behaviour-changes
---

- **A prebuilt `goHelperPath` for `go-public-api` is built from `cmd/go-public-api`** (#1111). The built-in now runs the Go SDK's `cmd/go-public-api` with the extractor request on stdin, so a program built from `./internal/helper` no longer works for it: rebuild it with `cd packages/extractors/sdk-go && go build -o <destination> ./cmd/go-public-api`. Without `goHelperPath` nothing changes. A module that fails to type-check now reports its error after `error: `, as `go-request-flows` does.
