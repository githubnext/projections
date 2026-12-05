---
section: behaviour-changes
---

- **`neutral-endpoints` and `quiet-endpoints` run only in animated mode, and a new `pane-marks` check holds side-by-side panes** (#417). A renderer without animated mode now skips both endpoint checks, since a held pane is a static comparison. `status-text` expects Before to name its removals and changes, and After its additions and changes; before, Before was only expected to name removals. The new `pane-marks` check loads each held pane with highlighting. It fails when Before marks something added or After something removed, or when a changed card's border and the band behind its status words aren't in the same hue, such as a tinted band on a neutral border. A custom renderer that draws its own cards can fail it. The kit's `EntityCard` and graph cards pass.
