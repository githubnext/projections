---
section: behaviour-changes
---

- **A prebuilt `goHelperPath` for `go-request-flows` is built from the Go SDK** (#982). The built-in now runs the Go SDK's `cmd/go-request-flows` with the extractor request on stdin, so a helper built from `packages/extractors/go-support/helper` no longer works for it: rebuild it with `cd packages/extractors/sdk-go && go build -o <destination> ./cmd/go-request-flows` (and `./internal/helper` for `go-public-api`). Without `goHelperPath` nothing changes. An invalid `inputs.detail` or `inputs.flagChecks` is now reported by the Go program, with the same message.
