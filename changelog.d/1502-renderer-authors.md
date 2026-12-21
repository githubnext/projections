---
section: renderer-authors
---

- **`link-shape` checks every frame of a scope switch, and the kit keeps square routes square while they move** (#1502). `link-shape` now also reads the routes drawn while a switch between the Changes scope and All moves them, and those at rest in the scope it lands in, and fails, rather than advises, a renderer whose routes are all square at rest when one leaves its shape mid-move: move routes with the kit, never by blending their points. `morphRoute(from, to, mix)` moves a square route corner by corner and `followEndpoints(route, source, target)` carries one with its cards run by run, each frame drawn with standard quarter turns; where `routesMorph(from, to)` is false, draw the route again at `redrawPresence(mix)`, and `pathSpline(d)` reads a route back from its path data. See [renderer kit: scope switches](docs/guides/renderer-kit-scope-switches.md#arrows-stay-square-while-they-move).
