---
section: behaviour-changes
---

- **Comparisons now include `groups`, so a comparison saved by an earlier version is no longer reproduced** (#1446). The default comparator and every comparator file write `groups`, so the default comparator's module digest and the rules interpreter's revision change: a saved comparison from an earlier version is checked against its extractions as saved, with a notice, rather than rerun; compare again to apply this version's. Comparator test snapshots gain `"groups": []` (or the groups found): run `projections check --update`. Older CLIs and viewers reject a comparison that has `groups`.
