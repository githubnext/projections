---
section: authoring
---

- **The Rust extractor SDK keeps diagnostics whole when a failure points to them** (#1509). `Context::diagnose` keeps the last 32 KiB of an extractor's diagnostics, which could drop the start of a failed helper's output that a failure says is in the run's log. The new `Context::diagnose_whole` adds text to the diagnostics whole, without the credentials of its URLs, ahead of the rest, and a helper run with `cx.tool(…)` that reports its own failure now has all its stderr kept that way.
