---
section: fixes
---

- **`projections view screenshot --page` no longer fails intermittently with "The viewer's page reported its state unreadably"** (#519). Read right after the page was opened, the viewer's page could still be swapping in its new document, which has nothing to read yet; that reading failed the capture instead of being read again. Waiting for the viewer's page, and for `--png`'s snapshot page, now reads it again until it says it is ready or failed, or the timeout passes, which still names the renderer it was waiting for.
