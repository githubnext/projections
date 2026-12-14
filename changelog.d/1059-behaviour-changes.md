---
section: behaviour-changes
---

- **Image sizes are exact, capped or hug the content, on each axis** (#1059): `--width` and `--height` on `show --png`, `compare --png`, `--apng`, `--frames` and `view screenshot` now set the image's exact size (the card's border box), and the new `--max-width` and `--max-height` cap it. Without either, an axis hugs the content, up to 4000 × 4096 CSS pixels, instead of a 1280-pixel viewport and an 800-pixel cap. Content larger than its box is scaled down to fit rather than cut off, and `--apng` and `--frames` hug one size that covers every frame instead of keeping the 1280 × 800 viewport. Replace `--height N` with `--max-height N` to keep a cap, and pass `--width 1280` to keep the old width. Passing both `--width` and `--max-width` (or both heights) is an error. The Action's pull request images now hug their content too.
