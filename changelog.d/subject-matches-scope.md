---
section: fixes
---

- **Every extractor SDK reports a literal subject glob outside the declared scope as an error, not as an absent subject**. `subjectMatches` (`subject_matches`, `SubjectMatches`) given a pattern without a wildcard, such as `ci.yml` with the scope `src`, used to report the subject as absent although the files there weren't listed; now it fails with the shared scope message, as `subjectExists` does. A pattern with a wildcard is matched within the scope as before, since the runner expands the scope's own globs against each revision. The Rust SDK's `subject_matches_any` leaves out alternatives outside the scope, and fails only when every one is. A shared conformance case holds every SDK to it, after the .NET fix in #1355. Thanks to @joefeser for the report and the fix.
