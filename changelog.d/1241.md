---
section: kit
---

- **`DataTable` can say each row's change at the end of its heading** (#PR). `statusPlacement="heading"` draws a row's change as its icon (`ChangeGlyph`) at the end of its first cell, inside the button that selects the row, in place of the Change column, for a table with no room for a column of words. Its words stay its tooltip and what assistive technology hears, so the `status-text` check passes, and its room is reserved on every row. The default, `column`, draws tables as before. See [Renderer kit: tables](docs/guides/renderer-kit-tables.md).
- **`DataTable` rows and `EntityCard` take `aliases`** (#PR), as graph cards and `Fold` do: the other entity or relationship IDs a row or card stands for, set as its `data-entity-aliases`, so the host finds it by any of them and the renderer checks count them as drawn. A renderer no longer sets the attribute itself after rendering.
- **A `DataTable` cell whose `render` returns an element keeps its text centred on its capitals** (#PR). Outside the diff, a first-column name wrapped in an element of the renderer's own sat about a third of a pixel low and failed the `label-centring` check; plain text was unaffected.
