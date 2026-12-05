---
section: fixes
---

- **The renderer check “No status text at the endpoints” no longer fails an item for its own name** (#PR). An endpoint `POST /Library/Movies/Added`, or a member named `Removed`, failed `quiet-endpoints` at Before and After because its label held a status word. The check now reads status from the parts that state it (`data-change-status`, and the kit's badges, status lines and tabs), where any status word still fails, and elsewhere in an item's text fails only a status word that the item's own ID, label or data doesn't hold.
