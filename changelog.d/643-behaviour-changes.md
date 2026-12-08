---
section: behaviour-changes
---

- **`explore` proposes `go-public-api` only for a module with a package other modules can import** (#643). A module of only commands (`package main`) and internal packages (an `internal` element in the import path), as an application's often is, is no longer proposed: the extractor leaves those packages out, so its picture was always empty. This applies to a root module, to the published modules below it and to each module of a repository without a root module. Packages in directories the Go tool skips (`testdata`, `vendor`, and those starting with `_` or `.`) don't count. `go-dependencies` is proposed as before.
