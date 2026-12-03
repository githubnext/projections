---
section: renderers
---

- **Single-dimension GitHub Actions matrices render horizontally**. A matrix that varies one dimension (such as `node: [22, 24]`) now places its values across one row with each run's mark beneath them instead of one row per value, restoring the layout from before the renderer moved to `MatrixGrid`. This keeps short workflows completely visible in short stages. `MatrixGrid` adds an `across` prop for this layout, and the harness now checks that compact scenarios open in a 1056 × 520 stage without scrolling.
