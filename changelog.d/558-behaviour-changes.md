---
section: behaviour-changes
---

- **The GitHub Action fails the job when a projection's structural rules fail** (#558). For each projection with a `.github/projections/<id>.rules.yaml`, the projection step now writes `projections/<id>.verification.json` beside the extraction, annotates each violation and lists them in the summary and comment, and fails the job when a required rule has an unexcepted violation, a rule errs, an exception is stale or loose, or the rules can't be enforced. Repositories without rules files are unaffected; set the new `enforce: false` input to report without failing.
