---
section: behaviour-changes
---

- **`region-insets` measures table rows and bands, and `status-text` finds a status word cut off part-way** (#976). Both missed a kit DataTable's own defects. `region-insets` measured only change regions, so a heading wrapped onto three lines could touch the header's lines; it now also measures each row and band that paints a surface and draws a line above or below it (`role="row"`, `tr`, a band surface), labels that wrap included, keeping 2px between their text and those lines. `status-text` took a status as a whole and passed it when any of its words showed, so a second part cut off beside a first in view passed; it now measures each word, and fails one that is cut off at a side with no ellipsis to say so, by a box inside the nearest one that scrolls. A renderer that passed may now fail either check: pad a row that holds several lines, or set its text as a label (`pk-label`), and let a status wrap or end its words in an ellipsis.
