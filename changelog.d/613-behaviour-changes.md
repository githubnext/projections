---
section: behaviour-changes
---

- **`rails-routes` identifies a `constraints` block by the keys it constrains** (#613). A `constraints` block's `scope` ID now ends with its sorted keys, or a constraint object as written up to its arguments (`scope:/ subdomain` where it was `scope:/`), and routes' and scopes' `data.scope` name it that way. The first comparison across this change shows those scopes removed and added, and the routes inside them modified: re-extract both sides with this release.
