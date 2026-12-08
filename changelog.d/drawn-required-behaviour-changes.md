---
section: behaviour-changes
---

- **A custom renderer that doesn't say what it draws fails its renderer checks** (#drawn-required). `projections check` and the Inspector's checks now run `drawn-reported`, which fails a renderer that acknowledges a paint without first sending `drawn`. Rebuild a kit renderer with the current SDK and it passes. A renderer on the SDK alone calls `client.drawn({items, changes})` before its first `rendered`. Hosts show such a renderer's breach beside its picture, but `--png` images leave it out. Every built-in renderer now says what it draws, so `adopt` judges each by its picture. It judges a change by the items it changed only for a renderer bundle built before `drawn` was required, and its message names that breach.
