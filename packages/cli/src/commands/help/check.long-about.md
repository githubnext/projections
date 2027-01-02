```text
Verifies projections end to end, running each one the way viewers will, and reports every check as pass, fail, warn or skip:
  definition   the working tree's definition is valid
  extraction   the working tree extracts into a valid extraction
  comparison   HEAD compares with the working tree (the working tree's definition applied to both)
  comparator tests  custom comparators pass the cases in the comparator.test.yaml (or X.comparator.test.yaml) beside them
                    (--update writes their snapshots)
  renderer     a custom renderer's bundle or committed output is there and newer than its sources; a package
               that builds it (renderer.json's build) is built first
  renderer checks  in a headless browser, the renderer passes the checks every renderer is held to
                   (neutral endpoints, still step holds, status in words, selection, phone width, ...)
```

Exits nonzero when any check fails.

With --static, it only validates, running no test case, extractor, build or
browser, so it's safe on every save and on a fork's pull request: each
definition is valid, rules and comparator files load, and a custom renderer's
bundle is there, valid and no older than its sources (one a declared build
hasn't produced yet is pending); with --from, the supplied extraction and the
rules over it. projections test runs the rest.

Without --static it still runs every step, and each step that moves to
projections test names the command that will run it: a later release narrows a
bare check to --static. --all keeps the whole run until then. Use projections
check --static and projections test after every change to a projection: they are
what an agent should run before saying a projection works.
