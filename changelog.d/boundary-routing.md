---
section: renderers
---

- **Graph relationships keep to the boundaries round cards** (#821). The graph, architecture and infrastructure views route relationships down the gaps between modules, resource groups and other boundaries. A route crosses an outline only to leave its source's boundary or enter its target's, square to it and away from its corners, and never runs along an outline or over a boundary's heading. A route from outside a boundary enters a card under its heading beside the heading. Before, a route that cleared every card could run along an outline, pass through an unrelated boundary or cross a heading. New scenario `graph/subnet-tiers`.
