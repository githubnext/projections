---
section: authoring
---

- **`explore --sweep --since` spreads a sweep over weeks** (#PR). In a busy repository, the last 100 merges (the `--last` cap) may cover only a few hours, so every candidate looked `quiet`. `--since` takes a date (`2026-11-01`) or a duration (`6h`, `30d`, `2w`, `3m`, `1y`) and sweeps the `--last N` changes (default 20) spread evenly across every change since then, from the newest to the oldest, with a note saying how many the window held. `adopt --since` does the same, and without `--last` or `--since`, `adopt` uses the latest sweep's window. The explore guide, the authoring guide and the quick start say to use it when a sweep's changes span only hours.
