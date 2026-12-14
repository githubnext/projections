---
section: fixes
---

- **The GitHub Action compares projections that name a built-in comparator** (#PR). A definition can name a built-in comparator by its ID (`"comparator": "api-compatibility"`, the form `explore` proposes for public-API projections), but the pull request comparison read any string there as a custom comparator file's path and listed the projection as not compared, because CI's artifacts don't carry custom comparators. Only a string that isn't a built-in comparator's ID names a comparator file now, so these projections are compared and drawn in the pull request comment. The CLI also no longer counts a built-in comparator's ID as one of the files whose uncommitted edits mark a projection as edited.
