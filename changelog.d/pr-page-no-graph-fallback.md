---
section: behavior-changes
---

- **A pull request artifact page that holds its custom renderer no longer carries the built-in renderer for its schema** (#TBD). That renderer was there as a fallback, and it was about 1.1 MB of the page (self-code-breakdown's page went from 3.2 MB to 2.1 MB). What changes: the Settings menu's Renderer choice, which let a reader switch such a page to the built-in renderer (Graph, for a `graph/v0` extraction), is gone, so those pages offer only the custom renderer and the table and text views. A custom renderer that fails to draw still shows the table and text views, as before. Pages that leave the custom renderer out (untrusted, or too large with it) still carry the built-in renderer and draw with it, built-in renderers the custom renderer declares it nests still come, and `--html` pages are unchanged.
