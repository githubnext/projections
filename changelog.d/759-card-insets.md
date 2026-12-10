---
section: fixes
---

- **A kit card's last line never sits on its bottom edge** (#759). Only the kit's own facts, chips, value lists and relationships kept the card's inset below them, so a renderer's own note ending a card (GitHub Actions' `+ 13 more needs, jobs not shown`) sat about 4 px from the edge. Now whatever ends a card's body keeps `--pk-card-inset-block` below it, and the `card-insets` check measures a comparison's diff too, from a card's last line to its edge or to its status band.
