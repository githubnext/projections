---
section: renderer-authors
---

- **A renderer can declare the `groups` capability to receive a comparison's `groups`** (#1446). Hosts strip `comparison.groups` from the `init` of a renderer that doesn't declare it, as they do a change's `context`, so a renderer that validates comparisons against an older schema keeps working. Kit renderers declare it, and `comparisonModel` carries the groups into `ComparisonModel.groups` by their rows, so the canvas draws the comparator's groups; for a comparison without them, the kit's own rule (`identicalChangeGroups`) groups as before.
