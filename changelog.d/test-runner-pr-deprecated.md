---
section: behavior-changes
---

- **`projections pr` is deprecated, and runs projections' code as `compare` does** (#PRNUMBER). A pull request is a forge's, not Projections', so the command is removed in 0.19.0; until then it warns on stderr, fetches the pull request's head as before and compares it with its merge base as `projections compare` does, running the projections' code as every command does, as a test runner runs tests. Compare a pull request with Git and `compare` instead: `git fetch origin pull/42/head`, then `projections compare main...FETCH_HEAD` ([comparing a pull request](docs/runner/pull-requests.md)). Its `projections.pull-request` document now says `"execution": "trusted"`, and no command reports `TRUST_REQUIRED` any more, which is deprecated.
