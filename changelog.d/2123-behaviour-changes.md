---
section: behaviour-changes
---

- **Running `typescript-public-api` or `effect-di` without `--trust` now fails** (#2123), and `projections list`, sweeps and `explore` list them as needing trust. Pass `--trust`, or `trust: true` in the Action, to run them.
