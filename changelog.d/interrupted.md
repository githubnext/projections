---
section: fixes
---

- **An interrupted `adopt` or `explore --sweep` concludes nothing** (#PR). Stopped by SIGINT or SIGTERM (Ctrl+C, Ctrl+Break) partway through its sweep, `adopt` still printed a complete-looking result, such as that a projection "showed no change … so nothing was bookmarked", and wrote its definitions. It now stops with `Interrupted after 9 of 20 changes, so nothing was adopted or bookmarked`, writing no definitions, bookmarks or kept results. `explore --sweep` likewise prints no signals or advice (its `--json-lines` keep the lines already written). Commands a shutdown request stops now exit with the status a shell gives the signal: 130 for SIGINT, 143 for SIGTERM.
