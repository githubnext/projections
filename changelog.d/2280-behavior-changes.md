---
section: behavior-changes
---

- **A bare `projections check` says which of its steps move to `projections test`** (#2280). Comparator and rule tests, the working tree's extraction and its audits, the comparison with HEAD, `--parity`, a renderer package's build and the renderer checks each name the `projections test` command that will run them (`moving` in `--json`), and `--png` names `projections show --png`. 0.18.0 makes a bare `check` with such steps fail, asking for `--static` or `--all`, so an unchanged script can't pass on less; switch scripts to `projections check --static` and `projections test`. `check --all` keeps the whole run until 0.19.0. `projections init` now suggests `check --static` and `projections test`.
