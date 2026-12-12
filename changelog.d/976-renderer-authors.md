---
section: renderer-authors
---

- **`DataTable` headings wrap onto at most three lines, then end in an ellipsis; `headingLines` sets the limit** (#976). A heading longer than its column wraps between its words, so the table narrows to its frame, and past three lines (`tableHeadingLines`) it ends in an ellipsis, the whole heading its tooltip and accessible name. Pass `headingLines={null}` for no limit, or another number; a column's own `headingLines` overrides the table's. The kit exports `LineLimitedText` for other text cut to a number of lines the same way (`text`, `lines`, `label` for a `pk-label` while whole). See [Data tables](docs/guides/renderer-kit-tables.md).
