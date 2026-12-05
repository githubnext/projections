---
section: renderers
---

- **Cards break long identifiers only between words, and keep a card's kind over its note** (#454). Graph and dependency-injection cards wrapped long names, member lists and values at any character (`OrderFulfillmentCoordinatorS` / `ervice`); they now break only after a space or one of `, . _ / - :`, or before a capital that starts a word inside a camelCase name, and cut a word longer than a whole line with an ellipsis, with the whole text in the card's tooltip. When a card's kind line runs out of room, its note now gives way first and the kind is cut at its end, where it used to keep the note and cut the kind at its start (`…dency · Inferred`). Identifiers in the kit's HTML lists, inline code and API signatures wrap the same way.
