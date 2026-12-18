---
section: renderer-authors
---

- **`link-shape` advises on routed links that aren't square runs with standard turns** (#PR). The new advisory check reads each link a renderer routes (`data-projections-route`) from its path data and reports a diagonal run, a swoop, a curve that isn't a quarter turn, a turn of another radius than the kit's `routeRadius` (smaller only to meet a turn, its start or its arrowhead's lead-in) and a kink. It reports advice, never a failure, so `projections check` passes as before; fix what it reports, or keep a reason.
