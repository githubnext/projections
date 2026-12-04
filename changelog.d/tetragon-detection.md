---
section: fixes
---

- **`projections explore` proposes `tetragon-policies` for repositories with Tetragon policies** (#PR). Explore never proposed it, however many policies a repository held. It now proposes it when a YAML file has a top-level `kind: TracingPolicy` or `kind: TracingPolicyNamespaced` with a `cilium.io` `apiVersion`, wherever the file lives (except tests, examples and vendored code). A CRD that defines those kinds doesn't count.
- **One malformed YAML file no longer fails a whole `tetragon-policies` extraction** (#PR). A file that a glob selects, that only mentions `TracingPolicy` and isn't valid YAML (documentation, say) is skipped, and a diagnostic names it. A malformed file that declares a policy still fails the extraction.
