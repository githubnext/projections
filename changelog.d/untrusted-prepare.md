---
section: fixes
---

- **Without `--trust`, an extraction says the declared prepare steps didn't run** (#PR). Once `.github/projections/environment.json` declared a prepare step, such as a build, `projections explore` listed a toolchain proposal as needing no trust. An untrusted sweep or `adopt` then read each revision without what the step prepares, and failed with only the compiler's error. `explore` now marks such a proposal `requiresTrust` and names the steps in `prepares`. An untrusted extraction in a workspace says which prepare steps didn't run and to rerun with `--trust`: in its failure, before the extractor's own words, and otherwise as a limitation of an approximate result, which isn't cached.
