---
section: behaviour-changes
---

- **A built-in extractor's tools are held to `execution.maxOutputBytes`** (#600). Each tool a built-in extractor runs, such as the Go helper of `go-public-api` or `cargo metadata`, may write as much to stdout as the extractor itself: 64 MiB unless the definition's `execution.maxOutputBytes` raises it, up to 128 MiB. Before, every tool had a fixed 128 MiB. A projection whose tool writes more than 64 MiB needs `execution.maxOutputBytes`, and its error names the value. See [extraction size](docs/runner/execution.md#extraction-size).
