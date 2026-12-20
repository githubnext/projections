---
section: fixes
---

- **`projections check` runs each scenario's renderer checks in fresh browser pages, and reruns a scenario whose page crashed** (#check-fresh-pages). Each scenario now starts in new pages (new browser contexts, so new renderer processes), so none inherits the memory the scenarios before it used; a run takes a few percent longer. A check page whose renderer process crashed used to look busy until the scenario's budget ran out, then fail it as out of time; now the crash is noticed at once, the scenario runs again in fresh pages, and its step says it did.
