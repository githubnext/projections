---
section: renderer-authors
---

- **The kit keeps square routes square while they move, and `link-shape` checks every frame of a scope switch** (#1502). `morphRoute` moves a square route corner by corner and `followEndpoints` carries one run by run, each frame drawn with standard quarter turns; `routesMorph` says when two routes can't be matched that way, so a renderer redraws the route at `redrawPresence` instead, and `pathSpline` reads a route back from its path data. `link-shape` now also reads the routes drawn while a switch between the Changes scope and All moves them, and those resting in the scope the switch lands in, and fails, rather than advises, a renderer whose routes are all square at rest when one leaves its shape mid-move. The harness's scoped known issues can be marked `flaky`: waived where read, never required. See [renderer kit: scope switches](docs/guides/renderer-kit-scope-switches.md#arrows-stay-square-while-they-move).
