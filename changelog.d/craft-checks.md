---
section: renderer-authors
---

- **Four craft checks, two of them advisory**. `touching` fails when two boxed values in a unit (chips, pills or tags) sit less than 1.5 px apart or overlap, and `repeated-headers` fails when most of a table's cells repeat both their row and column headings. `chip-density` and `mixed-treatments` report craft notes instead of failures: a unit with more than six boxed values (or one for every 15 characters of text), and a line that adds a decorative color to code or bold. Craft notes use the new `advice` status, which `projections check` reports as warnings and the workbench shows separately from failures. Across every built-in scenario, the two failing checks find nothing and the craft notes flag only the pills in `agentic-workflows`. See [the renderer checks](packages/renderers/testing/README.md#craft-notes).
