---
section: kit
---

- **Lanes for arrows down a corridor**. `routeBoxEdge` and `boxEdge` take a `lane`, where a drafted arrow's run down a corridor between cards sits off the corridor's middle, and report that run as `corridor`. `corridorLanes` spreads the runs drawn together that share a corridor a track apart, as `routeTracks` does for the runs that share a gap, and `corridorWidth` is the gap between cards a corridor of so many lanes needs. Of the corridors as near the way to its target, a drafted arrow now takes the one nearest its source.
