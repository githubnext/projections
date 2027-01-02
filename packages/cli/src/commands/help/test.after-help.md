```text
Examples:
  projections test
  projections test comparators rules                the fast loop: sandboxed cases, nothing extracted
  projections test extractors -p service-map        extract, audit and compare with HEAD
  projections test comparators -p service-map --update   write comparator tests' snapshots
  projections test renderers -p cards --scenario empty   one scenarios.json scenario, nothing extracted
  projections test renderers -p cards --scenario head --only opens-fitted   one renderer check on HEAD → working tree
  projections test renderers -p service-map --from edited.json   the renderer checks on a saved extraction
  projections test --no-browser --json
```
