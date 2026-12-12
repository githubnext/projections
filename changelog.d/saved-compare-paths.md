---
section: fixes
---

- **A saved comparison no longer holds the paths of the machine that made it**. `projections compare --before-extraction FILE --after-extraction FILE` wrote each file's path as given (on CI, the runner's absolute path) into the comparison's first notice, and extractor output supplied with `-p` recorded its path in its limitations, so a viewer opening the document showed those paths. The document now names each file by its name alone, with the commit it was extracted from (`before is a.json (extracted from commit 1a2b3c4d5e6f)`); the command's text still names the files as given.
