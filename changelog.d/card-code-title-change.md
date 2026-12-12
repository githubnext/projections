---
section: fixes
---

- **A kit card named in code by a change holds its pills in its name** (#PR). An `EntityCard` with `titleFont="code"` whose `label` is a `ValueChange` drew its pills over its identifier, subtitle and first fields: the code-font name, trimmed to its capitals since 0.5.0, ended at its first pill's first line, so a wrapped pill or the pill on the next line hung below it. The name now keeps its lines' own boxes, as a chip's or a relationship's label holding a change already does, and the card grows to hold every pill.
