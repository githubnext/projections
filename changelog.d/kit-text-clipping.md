---
section: fixes
---

- **A long change in a group's meta no longer fails `diff-clipping`** (#PR). A `ValueChange` in a kit `Group`'s `meta` whose old value ran past the group's edge left its words for assistive technology (", now") outside the meta's clip, so the group itself reported clipped content (`section.pk-group shows 272×1034px of its 340×1035px content`). The meta now clips everything it holds.
- **`stable-layout` no longer fails a diff that highlighting scrolls to its change** (#PR). In a tall diff whose change is below the fold, turning highlighting on scrolls the change into view, so every item's box moved by the same amount and the check reported each one as shifted. It now compares where each item sits in what scrolls around it, and still fails anything that status moves or resizes.
