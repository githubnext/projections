---
section: renderer-authors
---

- **Four craft checks, three of them advisory**. `touching` fails when two boxed values in a unit (chips, pills or tags) sit less than 1.5 px apart or overlap. `repeated-headers`, `chip-density` and `mixed-treatments` report craft notes instead of failures: table cells that repeat both their row and column headings, a unit with more than six boxed values (or one for every 15 characters of text), and a line that adds a decorative color to code or bold. Their findings use the new `advice` status, which `projections check` reports as warnings and the workbench shows separately from failures. Checked across every built-in scenario, `touching` finds nothing and the advisory checks flag only the pills in `agentic-workflows`. See [the renderer checks](packages/renderers/testing/README.md#craft-notes).
