```text
Runs every test file and everything that runs code, and reports each step as pass, fail, warn or skip. Name the
kinds to run, any number of them, or none for all of them:
  comparators  each custom comparator's cases in the comparator.test.yaml (or X.comparator.test.yaml) beside it,
               sandboxed (--update writes their snapshots, --coverage measures which rules they run); without -p,
               the test files of comparator files no projection uses too
  rules        each rules.test.yaml's cases, and that every rule fires and has a conforming witness
  extractors   the working tree extracts; a rerun gives the same extraction, as do its scope and its own files
               alone; the structural rules over it; HEAD compares with it; --parity compares a commit with CI's
  renderers    a custom renderer's build, then the renderer checks in a headless browser on the working tree,
               HEAD → working tree and its package's scenarios.json (--no-browser: only the build)
```

Exits nonzero when any test fails. projections check validates without running
any of them.

In CI, it examines only the commit checked out and fixtures: HEAD runs in place,
with what the job built (as --in-place does), and a comparator test's revision
case or --parity of another commit is skipped, saying so.
