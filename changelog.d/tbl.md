---
section: fixes
---

- **A data table keeps its Change column in the frame, however long a cell.** A `DataTable` column fitted to its content grew with its longest cell, so a long cell (a list of a dozen middleware) pushed the columns after it, the Change column among them, past the frame's edge: a changed row showed no status words, and a wide picture cropped them. A fitted column now grows to at most 24rem, past which its cells wrap between their words, and in a comparison the Change column is frozen at the table's right edge as the first column is at its left, so a row's status is always in view.
- **The `status-text` check fails a status drawn out of view.** An item whose name is in view but whose status words are past the edge of a box that scrolls or clips them (a table row whose Change column scrolled away) failed no check; `status-text` now names it.
- **A value a modified row gains is one added pill.** `ValueChange` (and so a `DataTable` cell) took an empty string, as a renderer's column gives for a field one version lacks, as a value, and drew an empty removed pill before the new one; an empty side now shows nothing, as a missing one does.
