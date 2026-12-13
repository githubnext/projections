---
section: fixes
---

- **Inspector checks against a renderer's development server no longer fail with "The check probe is unavailable"** (#PR). The development page started the renderer without waiting for the Inspector's check probe to load, so on a loaded machine the renderer could say it was ready, and the Inspector connect, before the probe listened. The renderer now starts once the probe has loaded.
