---
section: viewer
---

- **`--html FILE` writes a projection as one interactive page** (#PR). `projections show` and `compare` (and `show --from` a saved document) write a self-contained HTML file that opens from disk with no server and no network and presents the projection as the Inspector does without its surroundings, drawn by its real renderer: hover and select items, switch the scope, and, for a comparison, switch modes and scrub or play the transition. The file holds the document, the Engine and only the renderers it needs, each sandboxed as in the Inspector, and a custom renderer follows the same trust rule as `--png`. It combines with `--png` in one run and prints `Wrote FILE (SIZE)` to stderr. See [HTML pages](docs/runner/commands.md#html-pages).
