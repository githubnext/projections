---
section: behaviour-changes
---

- **`go-request-flows` groups a route alone under its prefix** (#1117). Each route is now in a route group (`routes:<prefix>`, a `module`) even when no other route shares its leading path segments, so a pull request that adds a second route under a prefix shows only that route added, not a new group round the route already there. A comparison against an extraction from an older `go-request-flows` shows each single-route group as added once; refresh the baseline with the new extractor to avoid that one-time difference. A custom composition that relied on a group having two or more routes can drop single-route groups in a pass of its own after `route-groups`.
