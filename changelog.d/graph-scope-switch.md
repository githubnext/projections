---
section: fixes
---

- **Switching a graph between Changes and All keeps the view and moves every card and relationship together** (#PR). The graph renderers moved their cards between the two layouts but framed the new one at once: the drawing's scale and scroll snapped to the new layout in the first frame, so the cards in view jumped, often thousands of pixels out of sight, and slid back. Now the card in view that both scopes draw stays where it is on screen at the scale drawn, and the rest of the drawing moves around it. A neighbour group's members (`3 unchanged packages`) open out of its card and fold back into it, and a relationship only one scope draws stays attached to its cards and fades with them. A custom renderer built on the kit's `GraphCanvas` gets the same.
