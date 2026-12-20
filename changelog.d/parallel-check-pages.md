---
section: authoring
---

- **`projections check` runs each scenario's renderer checks about twice as fast** (#881). The checks mostly wait on the frames they load, so a scenario's checks now run in up to three pages of the same headless browser at once, each taking every third check: one page on a machine with one processor, two on a machine with two. Results are identical, in the same order with the same messages. A fresh `init` scaffold's `check` took 33 s and now takes 19.5 s on an Apple-silicon Mac.
