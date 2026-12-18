---
section: fixes
---

- **Every extractor SDK reports a subject glob outside the declared scope as an error, not as an absent subject**. `subjectMatches` (`subject_matches`, `SubjectMatches`) used to match only the scoped listing, so a glob outside the scope reported the subject as absent although the files there weren't listed. Now, as `subjectExists` does, it fails with the shared scope message when a glob without a wildcard names a path outside the scope, or a glob's folders before its first wildcard lie wholly outside it (`ci/*.yml` with the scope `src`). A glob that reaches into the scope, such as `**/*.yml`, matches as before. The Rust SDK's `subject_matches_any` leaves out discovery alternatives outside the scope, and fails only when every one is. A shared conformance case holds every SDK to it. Thanks to @joefeser for the report.
