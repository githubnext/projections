---
section: authoring
---

- **A composition that names a pass a built-in doesn't have says so first** (#1229). When your composition puts a pass before or after a pass a composable built-in's library doesn't have, or replaces or leaves one out, the failure that names the passes it does have now comes before any other pass runs, in every Rust library and in the Go SDK's `requestflows` and `publicapi`. Before, the other passes ran first, so an earlier failure, such as a tool that fails, could hide the one that says what to fix in your composition. The built-ins' extractions are unchanged.
