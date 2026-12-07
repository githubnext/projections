---
section: fixes
---

- **The summary bar counts only what the Changes scope actually hides** (#PR). A kit renderer with a `subset` scope now tells the host, in a new `scope` message (`RendererClient.scope`), which unchanged items it draws as context beyond the host's scope: the items its `context` names (a changed package's dependents) and the owners and containers the kit adds. The host no longer counts them as hidden, so a dependency graph whose only project is drawn as its root card, or a canvas that draws every section as context, no longer says "1 unchanged project hidden" or "9 unchanged sections hidden" with Show all.
- **The hidden count names every kind it counts** (#PR). When what the Changes scope hides is of more than one kind, the bar says "7 unchanged items hidden" rather than naming only the first kind ("3 unchanged condition filters hidden"); its tooltip still names each kind.
- **A kit `Fold` is a marked band** (#PR). Every `Fold`, including `CardGrid`'s fold band across the grid, carries `data-projections-surface="band"`, so the `unchecked-surfaces` check no longer reports the kit's own fold band in a renderer built only on kit components.
