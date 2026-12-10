---
section: fixes
---

- **A failure's reason names the error, not stderr's last line** (#705). An extractor that reports no failure of its own is read from the first stderr line that names a file and line (`src/a.ts:924: TS2353: …`), never a warning, where the last line of a nested diagnostic named none.
- **Every workspace strategy that applies is offered** (#705). When no workspace can hold a commit (a disk too full for a copy), the error suggests `--workspace sparse` for a definition with a scope and `--workspace clone` where the filesystem clones copy-on-write, beside `--workspace worktree`.
