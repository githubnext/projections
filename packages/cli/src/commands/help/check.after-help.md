```text
Examples:
  projections check --static                             validate every projection, running nothing
  projections check --static -p service-map --from edited.json   a saved extraction and the rules over it
  projections check
  projections check -p service-map --no-render          the fast loop: definition, extraction and comparator tests
  projections check -p cards --scenario empty   the renderer's fast loop: one scenarios.json scenario, nothing extracted
  projections check -p cards --scenario head --only opens-fitted   one renderer check on HEAD → working tree
  projections check -p service-map --no-render --update  write comparator tests' snapshots
  projections check -p service-map --no-render --coverage  which comparator rules the tests run
  projections check -p service-map --png /tmp/service-map.png
  projections check -p service-map --json
```
