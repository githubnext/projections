---
section: fixes
---

- **Long identifiers wrap before the bracket that opens their arguments** (#PR). A list member or name longer than a line, such as `categorize(transactions)`, was cut with an ellipsis and lost its argument list, because `(` wasn't a place a line could break. The kit's `wrapText` and `BreakableText` now also break before a `(`, `[` or `<` that opens an argument list, index or generic after a name (`categorize` / `(transactions)`), never inside the name or just inside a bracket, and the `text-breaks` check fails a line broken right after an opening bracket or right before a closing one.
