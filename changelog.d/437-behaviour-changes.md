---
section: behaviour-changes
---

- **`rails-routes` moves a block's constraints from its routes to a new `scope` entity** (#437). A route's `data.constraints` and signature now list only the constraints it or its resource declares, and `data.scope` names the scope that gives it the rest. Comparison rules that read a route's inherited constraints should read its scope's `data.constraints` instead, following `data.scope` to the enclosing scopes. The first comparison across this change shows each constrained route's signature losing the inherited constraints.
