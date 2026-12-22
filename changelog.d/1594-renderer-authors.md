---
section: renderer-authors
---

- **The `scope-switch` check fails a move in which something vanishes in one frame, and the kit has `departurePresence` to fade it out** (#1594). Something in view that only the old scope drew must fade out or leave the view rather than vanish; the page glide does this for what CSS lays out with no code of its own, and a renderer that moves its own picture keeps drawing what only `from` draws, at `departurePresence(mix, closes)`, the mirror of `arrivalPresence`. See [renderer kit: scope switches](docs/guides/renderer-kit-scope-switches.md).
