---
section: fixes
---

- **Graph block trays use the stage colour** (#PR). The tray drawn around a block of graph cards (#272) used to be filled with the inset surface colour, so a graph whose block reached the side of a fitted view failed the `stage-surface` renderer check. It is now filled with the stage colour and distinguished by its border and by hiding the dot grid inside it.
