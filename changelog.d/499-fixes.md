---
section: fixes
---

- **`openapi-spec` reads a JSON document whose numbers pass JavaScript's safe-integer range** (#499). A committed `openapi.json` bounding `int64` values by `9223372036854775807` or `-9223372036854775808` failed with "isn't valid JSON", though `projections explore` proposed it. Such numbers now read exactly and show unchanged in signatures (`integer(minimum: -9223372036854775808, maximum: 9223372036854775807)`); an integer past 64 bits keeps its digits. Explore's check for documents of the same API reads them too.
