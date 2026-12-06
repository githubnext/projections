---
section: fixes
---

- **`--png` no longer cuts off a graph taller than its frame at the width it fits the image to** (#522). Measuring how wide content is at its own size, the image laid it out on a page as short as the card, where a renderer fitting both sides drew it smaller: a GitHub Actions graph of a dozen jobs measured narrower than it is, the image widened too little and cut off a card at its edge, and the warning said the content needed as many pixels as the image had. The page is now as tall as its renderer asks for while measuring, a card captured again is always wider until it fits or reaches the widest page, and the warning names how much width the content needs only when that is more than it has.
