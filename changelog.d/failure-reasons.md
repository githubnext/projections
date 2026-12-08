---
section: authoring
---

- **Extractors report why they failed, and warnings that don't fail them** (#PR). A failed extractor can write a failure report on stdout, a summary and its first error located at a file and line, which the runner names as the reason, then adds what only it knows: what the run borrowed (the working tree's packages, for a commit whose lockfiles differ, and that `--trust` installs its own). Every SDK reports both: `fail()` and `warn()` in TypeScript and Python, `fail` and `Context::warn` in Rust, `Fail` and `Request.Warn` in Go; warnings go among the saved extraction's limitations. See [failures and warnings](docs/contracts/extractors.md#failures-and-warnings). The TypeScript public API extractor reports its first TypeScript error this way, by its headline, rather than the end of a nested explanation.
