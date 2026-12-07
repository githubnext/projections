---
section: behaviour-changes
---

- **`rails-routes` route constraints follow Rails' rules for each route** (#597). A route's `data.constraints` and signature now hold the requirement of each of its path segments in path order, including one an enclosing block declares, followed by the request constraints it or its resource declares. A key for a segment the route doesn't have is no longer listed, and `data.scope` names the innermost constrained block that gives the route a request constraint (`null` when no block does). The first comparison across this change shows routes in constrained blocks gaining their segments' requirements or losing ones Rails ignores: re-extract both sides with this release.
