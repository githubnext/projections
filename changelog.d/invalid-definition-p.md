---
section: fixes
---

- **An invalid definition file named with `-p` is an error, not a reason to use a built-in definition** (#PR). When the working tree's `.github/projections/<id>.json` failed validation and its ID matched a projection `projections explore` proposes, `compare -p <id>` and `show <revision> -p <id>` extracted with the proposed built-in definition and its default inputs (a Go module's `./...`, say) and never mentioned the invalid file. `compare`, `show` and `enforce` now fail before extracting anything, with the `INVALID_DEFINITION` code and each problem's file, line, column and JSON pointer, as `check` reports them. The `projections.error` schema gains that code and the diagnostic's optional `location` and `pointer`.
