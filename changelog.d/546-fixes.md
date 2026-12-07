---
section: fixes
---

- **Long names keep their first letters, and wrapped operations keep their rows** (#546). In the `api` renderer, a long name with no parameters lost its first characters ("send" drew as "end"): its unbreakable segments inherited the signature's hanging indent, which the kit's `BreakableText` now resets. An operation whose signature wraps onto several lines before its response now grows its row, where it used to keep one line's height and draw its text over the rows above.
