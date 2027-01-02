```text
Examples:
  projections check --static                             validate every projection, running nothing
  projections check --static -p service-map --from edited.json   a saved extraction and the rules over it
  projections check -p service-map --static --json
  projections check -p service-map --all                 every step, as check ran them before 0.17.0
Tests, extractions and renderer checks: projections test (projections test --help)
```
