---
section: fixes
---

- **A Starlark script can no longer misstate what a built-in read** (#2094). In `openapi-spec`, `graphql-schema` and `kubernetes-resources`, `add` refuses an ID the built-in gives what it draws, in this revision or another, as an item's ID or in its `previousIds`. A removed declaration added back, or a new one claiming another revision's, would have read as modified rather than removed and added. In `github-actions-jobs`, `value` refuses every name the workflow could declare about a job, such as `container`, even on a job that declares none. A job that calls a reusable workflow keeps what it declares, and a team's convention may still fill in the rest, such as its `environment`. `kubernetes-resources` no longer draws a document in one of Kubernetes' own API groups whose kind isn't capitalized (`apiVersion: v1`, `kind: team`), which no cluster serves, or whose API group isn't a DNS subdomain (`team:example.com/v1`).
