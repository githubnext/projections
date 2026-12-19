---
section: fixes
---

- **`status-text` no longer fails a graph card cut at the canvas's edge** (#1377). The check finds an item's status drawn out of view while its name is wholly in view. It took a card's name from its first painted text, which on a kit graph card is the kind caption above the title. A changed card at the scrolling canvas's edge, its caption in view but its title cut, read as in view, and its `Modified` footer as out of view. An item with an accessible name of its own (`aria-label`) is now named by the painted text that name holds, so such a card is the reader's to scroll to, as any item at the edge is. An item whose name is in view still fails when its status is cut off.
