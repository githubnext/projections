---
section: fixes
---

- **A definitions directory holding only `environment.json` no longer drops candidates from a sweep** (#PR). Once `.github/projections` held only the environment file (the step explore's build needs ask for), explore read the built-in defaults as the repository's definitions. `explore --list` then called `workspace-dependencies` adopted, and `explore --sweep` left it out without saying so. The environment file now counts as no definition, and a sweep tries every candidate that no definition stands for, so its row says why if it can't run.
