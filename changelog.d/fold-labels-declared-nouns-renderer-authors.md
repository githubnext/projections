---
section: renderer-authors
---

- **The kit counts kinds only in declared words** (#PR). `KindNouns` and `useKindNoun` give a kind's declared words, the definition's noun else the renderer's, or `undefined` where neither declares one (`declaredKindNoun`); `kindNoun` still falls back to the host's words for the summary bar. `kindCountText(count, kind, noun)` counts items the way the kit's cards do: `3 packages`, else `service (3)`. `massFoldLabel` takes the fold's kind before its noun, which may be `undefined`; `foldLabel` and `scopedModel` take the declared words to count in (`KindNounOf`, `undeclaredNouns` by default); and `Fold` takes a `kind` in place of `noun` for items without a declared plural, counted as `declaration (12) unchanged`.
