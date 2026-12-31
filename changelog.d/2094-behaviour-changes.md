---
section: behaviour-changes
---

- **`kubernetes-resources` no longer draws documents no cluster serves** (#2094). It leaves out a document in Kubernetes' core group whose kind isn't capitalized (`apiVersion: v1` with `kind: team`), and one whose API group isn't a DNS subdomain (`apiVersion: team:example.com/v1`). Kubernetes' own groups serve only its own kinds, which are capitalized, and an API group is always a DNS subdomain, so neither is an object a cluster would accept. A projection that drew one before no longer shows it, and a comparison with an earlier extraction shows it as removed.
