---
section: renderer-authors
---

- **Mark view context so the checks don't compare it** (#482). `contextAttribute` (`data-projections-context`) marks text that describes the view around an item rather than the item, such as a count of what else the view shows; the neutral-endpoints and diff-neutral checks leave it out. The kit's graph cards set it on a kind-line note when the renderer's `KindLineText` has `context: true`. The opens-fitted check also accepts a left-to-right layout opened at the drawing's left on the top of what the view reaches across.
