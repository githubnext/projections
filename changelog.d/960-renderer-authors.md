---
section: renderer-authors
---

- **`ValueChange` shows its values whole by default** (#960). Its `limit` now defaults to `false`: a long changed value wraps between its words rather than ending in an ellipsis at 48 characters. To keep the old cut in a dense row held to one line, pass `limit={valueChangeLimit}`. `SvgValueChange`, on its one SVG line, still cuts at `valueChangeLimit` by default.
