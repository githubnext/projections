---
section: fixes
---

- **Long playbacks record again at the default frame rate**. `--apng` and `--frames` (and so the Action's animated comments) ran the renderer frame out of memory partway through a long playback, such as a three-step comparison at 12 frames a second, and failed with "The renderer did not finish painting". Each frame is a fresh navigation, but the browser keeps the renderer frame's process across them, and the earlier frames' garbage piled up there faster than it was collected. The recorder now has the browser collect it before each frame, so every renderer records the whole loop.
