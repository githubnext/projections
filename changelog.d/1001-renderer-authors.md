---
section: renderer-authors
---

- **Nothing derives a word from a kind's name** (#1001). `humanizeKind`, `pluralWord`, `kindWords`, `adjectivalKind` and `sentenceCase` (with its list of names written in lowercase) are gone from `@githubnext/projections-renderer-sdk/presentation`, and the kit's `kindNoun`, `pluralKind` and `humanizeKind` re-export with them. Declare a noun for each kind your renderer draws (`declaredNouns`, see `DeclaredNouns`) or count it with `kindCountText(count, kind, noun)`, which writes a kind without one as written: `service (3)`. `countText(count, singular, plural)` now needs its plural, and a `SummaryKindCount` its `noun`. A lint rule, `words/no-derived-plurals`, reports a template that appends an ending to a value (`${noun}s`), a conditional that picks one (`count === 1 ? '' : 's'`) and the removed names. Write a word that starts a label out in its own case; a kind or a declared noun shows as written.
