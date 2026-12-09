---
section: renderer-authors
---

- **`listChange` and `ListChangeMark` draw a list's change as the list** (#667). `listChange(before, after)` in `@githubnext/projections-sdk/kit` returns both lists whole, in their own order, with only the items one side alone has marked `added` or `removed`; `ListChangeMark` draws such an item where it stands, in its change's hue with its sign. Use them where a list's members alone (`listMembers`) would leave a gained item without the list it joined.
