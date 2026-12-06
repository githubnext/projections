---
section: fixes
---

- **`--png` no longer cuts a card's content off at its top or bottom without warning**. A renderer can draw its content larger than the height it asks for: a dependency graph's diff given a `--width` too narrow for it opens on its changes at its smallest readable text, and cut off the cards above and below them, through a card's header at the top or mid-card at the foot. Content that runs into a frame's top or bottom now counts as cut off: without `--height`, the card grows to the content's own height, up to the tallest snapshot, and warns when that still can't show it whole; with `--height`, the image keeps that height and warns.
