---
section: renderer-authors
---

- **One route primitive, `orthogonalSpline`** (#1421). The kit draws every route with `orthogonalSpline`: straight runs and quarter turns of `routeRadius`, plus a brief S for a sideways shift under two turns. `sBend`, `smoothRoute` and `roundedSpline` keep to it by construction, and `briefShape` and `briefSpline` draw a brief S on its own. `orthogonalize` and `turnRadii` are exported too. `RouteOptions.radius` and `roundedSpline`'s `radius` argument are removed, and `RouteOptions.joined` marks an S that continues a route. A renderer that drew its own corners at another radius should draw them with `orthogonalSpline` to pass `link-shape`.
