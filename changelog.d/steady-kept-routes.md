---
section: fixes
---

- **A graph relationship between cards that never move no longer fades out and back in when a card arrives elsewhere** (#1866). Each layout of a transition is routed on its own, so a card arriving in another part of the graph could send a route between two still cards round the other side of a third, which no morph can follow: the route faded out on one course and in on the other while nothing it joins moved. Such a route now keeps one course that fits every layout throughout, wherever that leaves fewer routes fading and no route moving along it mid-move, within a bounded amount of work per transition. Seven relationships the kit listed as known to fade (in `module-graph-layered` and `module-graph-wide`) now stay drawn, and come off `packages/renderers/kit/browser/invariants/known-fades.json`.
