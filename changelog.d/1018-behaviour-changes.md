---
section: behaviour-changes
---

- **`explore --sweep` fails on a `-p` ID that names no projection** (#1018). An ID that is neither a projection the repository defines nor a candidate explore proposes (such as an extractor ID, `-p github-actions-jobs`, where the projection is `github-actions-jobs-ci`) used to fail only its own row: the sweep extracted nothing and exited 0. It now fails before sweeping, exiting nonzero, naming the unknown ID and suggesting the projection it most likely meant, in text and with `--json`. Scripts and CI steps that passed a bad ID and relied on exit 0 now fail: name a defined projection (`projections list`) or a candidate (`projections explore --list`). A sweep whose named projections all need `--trust` still exits 0. `adopt`'s unknown-ID error suggests the nearest candidate too.
