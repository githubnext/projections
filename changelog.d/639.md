---
section: fixes
---

- **Kit `DataTable`, `RelationshipItem` and `MatrixGrid` pass the renderer checks with the content they're documented to hold** (#kit-check-fixes).
  - A `DataTable` row's status sits on whole pixels however tall the row. In a row that wraps, as tall as its lines (a 19.5 px line height makes two lines odd or fractional), the status icon was centred on a fraction of a pixel, so `centred-pixels` failed a table in a renderer that draws no icon of its own. It now sits on the whole pixel at or just above the row's centre, as a table cell centres an odd leftover.
  - A `RelationshipItem` holding a `ValueChange` shows both values. Its label set the pills' own labels with no line height, as it sets inline code, so `layout="inline"` cut off the new value after the arrow and `layout="stacked"` drew both pills over each other; the label now keeps its lines' own boxes, as a chip holding a value change does, and a label in a label keeps its line height.
  - A `MatrixGrid` cell's content is a label (`pk-label`) centred on its capitals, so `label-centring` passes for a cell holding text, code or a number, and content the renderer sets in a `pk-label` of its own no longer fails it.
