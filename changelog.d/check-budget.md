---
section: authoring
---

- **`projections check` gives each scenario's renderer checks a budget measured by its first render, and keeps what finished when it runs out** (#PR). The budget was two minutes plus a second for every ten entities beyond a thousand, so medium outputs of 400 to 700 entities, and a 9-job workflow graph, timed out with the size scaling never applying, and a timeout threw away every check that had finished. A scenario's budget is now 60 times its first render (which the checks already make, to read the renderer's modes), at least 2 minutes and at most 15; `--timeout` still overrides it. When it runs out, the checks that finished keep their results, only the one still running fails, with how long it ran, and the step says how to rerun just it (`--scenario … --only …`). The renderer testing package's `runChecks` gains `onStart` and `onLoaded` callbacks, and the stage `startChecks` and `checkProgress`.
