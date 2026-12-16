---
section: authoring
---

- **A composition that names a pass a built-in doesn't have says so first** (#1229). When your composition puts a pass before or after a pass a composable built-in's library doesn't have, or replaces or leaves one out, the failure that names the passes it does have now comes first, in every Rust library and in the Go SDK's `requestflows` and `publicapi`: before any other pass runs, and before the extraction reads a file or snapshot, loads packages or runs a build. When a composition names more than one missing pass, the first is the one reported, and leaving out the pass that reports it doesn't hide it. Before, an earlier failure, such as a tool or a build that fails, could hide the one that says what to fix in your composition. Each library's `Passes::check` (`Passes.Check` in Go) says the same without running anything. The built-ins' extractions are unchanged.
