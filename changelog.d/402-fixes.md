---
section: fixes
---

- **The database renderer opens on the item `--entity` focuses** (#402). It used to ignore a focus request, so a large schema that opens zoomed (below the opening floor when fitted) started on its first table or first change wherever the focused item was. It now starts with that item centred where it fits, else at its top left; a folded item's focus opens on its fold.
