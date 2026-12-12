---
section: renderers
---

- **Fold, group and tray labels count a kind in its declared words, else as written** (#PR). The Changes scope's folds and neighbour groups, folds of a dozen or more cards removed or added together, a card grid's bands of unchanged cards and a graph's sibling trays used to derive a kind's English plural from its name when neither the definition nor the renderer declared a noun for it (`3 unchanged services`, `48 tables removed`). They now count it in the definition's noun, else the renderer's, and with neither, write the kind exactly as extracted with the count after it: `service (3) unchanged`, `table (48) removed`, `Hide removed table (48)`, `tool (11)`, and in a list, `Unchanged: 6 columns and index (2)`. Declare a noun for a kind (`presentation.kinds.<kind>.noun`) to have it counted in words.
