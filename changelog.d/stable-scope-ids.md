---
section: fixes
---

- **`rails-routes` scopes keep their IDs when a constrained block is added** (#PR). A constrained block's ID was its path numbered by declaration order (`scope:/`, `scope:/ #2`), so adding one block, such as a `constraints:` hash on a `scope` around every route, renumbered each later block at that path, and a comparison showed them modified with each other's constraints and the last one added. A `constraints` block is now identified by its path and the keys it constrains, or a constraint object as written up to its arguments (`scope:/ subdomain`, `scope:/ AdminConstraint.new`), and a `scope`, `namespace` or `controller` block by its path. Only a block identical to an earlier one at its path is numbered (`scope:/ subdomain #2`).
