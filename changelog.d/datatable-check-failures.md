---
section: fixes
---

- **The kit's `DataTable` centres a column's rendered text on its capitals, and wraps headings so a wide table fits its frame** (#PR). Two cases the checks failed that #639 didn't cover:
  - A column whose `render` returns plain text (a string or a number), as a first column that draws each row's label does, wasn't set as the cell's own text: outside the diff it sat 0.38px low of its centre, failing `label-centring` in every row of an extraction and in the progress modes, in either font (mealie trial, F-ed7600325012; the rename pills it named are the same cells). Plain text a `render` returns is now the cell's text, a label, as its value is; rendered elements (a `ValueList`, a link) keep their own lines.
  - Headings never wrapped, so a table whose headings were longer than its values ran past its frame and scrolled sideways, which a still image can't: with the default `frozen` the pinned Change column covered the last columns (`diff-clipping`), and with `frozen={false}` the Change column was out of view (`status-text`) (hono trial). Headings now wrap between their words as cells do, so the table narrows to its frame; a table with room keeps every heading on one line, unchanged, and on a phone a table wider than its frame still scrolls sideways, its heading row as tall as its longest wrapped heading.
