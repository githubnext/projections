---
section: fixes
---

- **The "Change status as text" check no longer fails on a graph card cut off at the canvas's edge** (#1377). On a large graph, a changed card can sit partly past the edge of the scrolling canvas. Its title is cut off there, so the card is the reader's to scroll to, as any item at the edge is. The check read the card's small kind caption, still in view above the title, as its name. It took the card for one wholly in view, and failed it because its `Modified` footer was out of view. The check now finds an item's name by the label its extraction gives it, whole or cut short in an ellipsis. It still fails an item whose name is in view while its status is cut off.
