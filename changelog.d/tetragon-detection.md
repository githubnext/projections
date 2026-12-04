---
section: fixes
---

- **`projections explore` proposes `tetragon-policies` for repositories with Tetragon policies** (#PR). `explore` never suggested the extractor before. It now proposes it when a YAML file has a top-level `kind: TracingPolicy` or `kind: TracingPolicyNamespaced` with a `cilium.io` `apiVersion`, outside tests, examples and vendored code. CRDs that define those kinds don't match.
- **One malformed YAML file no longer fails a whole `tetragon-policies` extraction** (#PR). When a glob selects a file that isn't valid YAML and only mentions `TracingPolicy` (such as documentation), extraction skips it with a diagnostic naming the file. A malformed file that declares a policy still fails the extraction.
