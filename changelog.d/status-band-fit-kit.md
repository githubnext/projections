---
section: kit
---

- **`statusFit` fits a card's status explanation instead of cutting it** (#1192). `GraphCanvas` takes `statusFit: 'fit'` (type `StatusFit`): a card widens for its status's lone explanation (`StatusPart.explainsChange`) up to `cardWidthRange.max`, and a diff card wraps it between words onto two lines, its icon on the first line. The default, `cut`, draws as before. `diffCardSpacing` is now exported.
