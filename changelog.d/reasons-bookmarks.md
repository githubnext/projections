---
section: fixes
---

- **A sweep reports a tool's error, not a warning it printed first** (#PR). When a built-in extractor's tool failed after printing a warning (Django's `UserWarning: SECRET_KEY …` before an `ImportError`), a sweep cell's `error` in `--json` and `--json-lines` ended with that warning. It now names the tool's last error line (`… exited with exit status: 1: ImportError: …`), or the tool's first and last lines when none looks like an error. The cell's `stderr` still keeps everything the tool said.
- **`adopt` and `doctor` warn when `.gitignore` ignores the bookmarks file** (#PR). In a repository that ignores dotfiles (`.*`), `adopt` wrote `.projections-bookmarks.json` without saying anything, and `bookmark list`, `bookmark run` and `view show` then found no bookmarks. `adopt` now warns once, naming the rule (for example `.*` at `.gitignore:1`) and the fix: add `!.projections-bookmarks.json`, or commit the file with `git add -f`. `projections doctor` flags it too.
