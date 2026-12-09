---
section: fixes
---

- **`--png` of a large comparison takes about half as long** (#PR). Fitting the image to its content opened the snapshot page again for every probe, and each opening presents the whole comparison again (seconds for a container of thousands of items). It now measures the largest page once for every widening, opens a widened card as tall as it already grew, keeps a probe's height across its change of density and measures a probe as wide as the capture from the capture: a 4,500-item dependency-injection comparison went from 137 s to 70 s, drawing the same image.
