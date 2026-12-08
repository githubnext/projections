---
section: fixes
---

- **The database renderer opens a large schema across narrow stages instead of a grid that scrolls sideways** (#database-target-lanes). A schema whose foreign keys need more lanes beside its stacked cards than the cards are wide used to wrap into a desktop-shaped grid, which at a narrow stage opened at the readable text floor several stages wide. Now the keys to one row share a lane: a trunk each key leaves on its own branch, into its own port and arrowhead. A schema whose keys mostly reference a few hub tables stacks in a narrow gutter, opening across any stage and scrolling down. A hovered or selected link is drawn over the others, so it reads whole along a shared trunk. A schema too large even for shared lanes still wraps, now into a grid no wider than the stage shows at the text floor unless its ranks alone are wider.
